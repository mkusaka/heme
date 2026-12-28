//! `pkg/terminal/screen.blood`.
use crate::*;

pub(crate) const TTY_RX_CAP: u64 = 4096;

/// The last frame's app revision, look and size key, hover cell and ground stamp.
/// `Screen.present` also checks repaint requests and the encoder's palette and depth flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
pub rev: u64,
pub look: u64,
pub hover: Option<Spot>,
pub ground: u32,
}
rt::shown_piece!(Drawn);
impl std::fmt::Display for Drawn {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Drawn {{ rev: {}, look: {}, hover: {}, ground: {} }}", self.rev, self.look, rt::Shown(&self.hover), self.ground)
}
}

/// Pre-`present` encoder state used by `Host.show` to skip redundant C256 re-encodes or restore
/// cursor, link, and inline-area tracking before discarding an unsent `out` frame.
///
/// The four palette/depth fields (`pal_pending_to`, `pal_gen`, `pal_on`, `depth`) record encoding
/// provenance only and are intentionally not restored by `restore_encoder_from_snap`: `diff` never
/// modifies them, while `palette_define`, `Host.set_palette`, and `encoder_follow` advance them
/// to reflect live terminal wire and look state before `Host.show` rolls back tracking.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PresentSnap {
pub(crate) col: u64,
pub(crate) row: u64,
pub(crate) pen_link: u64,
pub(crate) area: u64,
pub(crate) pal_pending_to: u64,
pub(crate) pal_gen: u64,
pub(crate) valid: bool,
pub(crate) inline: bool,
pub(crate) pos_known: bool,
pub(crate) cursor_known: bool,
pub(crate) cursor_shown: bool,
pub(crate) pal_on: bool,
pub(crate) depth: ColorDepth,
}

/// Captures `e`'s pre-`present` tracking fields and palette/depth provenance.
pub(crate) fn snap_from_encoder(e: &Encoder) -> PresentSnap {
PresentSnap { col: e.col, row: e.row, pen_link: e.pen_link, area: e.area, pal_pending_to: e.pal_pending_to, pal_gen: e.pal_gen, valid: true, inline: e.inline, pos_known: e.pos_known, cursor_known: e.cursor_known, cursor_shown: e.cursor_shown, pal_on: e.pal_on, depth: e.depth }
}

/// Restores `e`'s tracking state from `snap` before discarding an unsent `out` frame, preserving
/// any later `encoder_forget`, nonzero `area`, and `inline` mode change. Intentionally leaves the
/// four palette/depth provenance fields (`pal_pending_to`, `pal_gen`, `pal_on`, `depth`) untouched.
pub(crate) fn restore_encoder_from_snap(e: &mut Encoder, snap: PresentSnap) {
if !snap.valid {
encoder_forget(e);
return;
}
// `diff` always sets `cursor_known = true`, so `false` means `encoder_forget` ran later.
let forgot_after: bool = !e.cursor_known;
e.pen_known = false;
e.pen_link = snap.pen_link;
if e.inline == snap.inline {
e.pos_known = !forgot_after && snap.pos_known;
e.col = snap.col;
e.row = snap.row;
if e.area == 0 {
e.area = snap.area;
}
} else if !e.inline {
e.pos_known = false;
}
e.cursor_known = !forgot_after && snap.cursor_known;
e.cursor_shown = snap.cursor_shown;
}

#[derive(Clone, Debug)]
pub struct Screen {
/// Whether the caller requested a repaint on the next `present`.
pub dirty: bool,
pub grid: Grid,
pub enc: Encoder,
pub look: Look,
pub caps: Caps,
pub keys: Decoder,
pub out: Bytes,
pub cols: u16,
pub rows: u16,
pub drawn: Option<Drawn>,
/// Input not yet decoded. `read_event` adds each read's bytes, so a sequence a read cut in
/// two is whole when its rest arrives; the spans in events index this buffer.
pub rx: Bytes,
pub fresh: bool,
/// Whether the next `fresh` read is a host-synthesized resize/resume report.
pub(crate) fresh_report: bool,
/// Whether the unread tail staged by the latest read is a host-synthesized report.
pub(crate) pending_report: bool,
/// When a pending incomplete escape, reply, or paste expires; 0 for none.
pub esc_due: u64,
/// Bytes of `rx` already observed under `esc_due` (matches `InputStream.observed`).
pub(crate) rx_observed: u64,
/// The terminal itself has reported the size the screen has (DEC mode 2048), so the host's
/// report of that size is the same change and not another.
pub inband: bool,
/// The modes the terminal's answers allow (`Host.show` writes them), and whether it has the
/// focus (DEC mode 1004; `Event.Focus`), true until it says otherwise.
pub modes: Modes,
pub focused: bool,
/// The rows of an inline screen (`HostOptions.inline`), 0 for the alternate screen, and the
/// terminal's own rows, which an inline screen may have fewer of.
pub inline: u16,
pub trows: u16,
pub(crate) out_snap: PresentSnap,
/// Inline row count of the `td_area` reservation encoded inside `out` (0 if none or already flushed).
pub(crate) out_inline_rows: u16,
/// Last override values mirrored between `look` and `caps` so clearing a field on `look` is not reverted.
pub(crate) last_block_truecolor: bool,
pub(crate) last_force_truecolor: bool,
pub(crate) last_force_hyperlink: Option<bool>,
}

/// Cap on eager `Screen.out` preallocation (256 KiB); larger worst-case frames grow on demand.
pub(crate) const SCREEN_INIT_OUT_CAP: u64 = 262_144;

pub(crate) fn sc_out_cap(cols: u64, rows: u64) -> u64 {
frame_capacity(cols, rows).min(SCREEN_INIT_OUT_CAP)
}

pub(crate) fn sc_caps_from_look(look: Look) -> Caps {
Caps { color: look.depth, glyphs: look.glyphs, glyph_override: look.glyph_override, osc8: look.links, bce: look.bce, in_screen: look.block_truecolor, explicit_cursor_pos: look.explicit_cursor_pos, width_method: look.width_method, force_truecolor: look.force_truecolor, force_hyperlink: look.force_hyperlink, osc52: false, rep: false, grapheme_clusters: false, mux: Mux::None, kind: Kind::Unknown, ver_major: 0, ver_minor: 0, ver_patch: 0, from_xtversion: false, remote: false, env_tmux_inner: false, env_wcwidth_hint: false, env_grapheme_hint: false, kitty_keyboard: true, mode_2027: MODE_2027_UNKNOWN, force_width: None, notify: NotifyProto::None, explicit_width: false, scaled_text: false, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, bracketed_paste: false, focus_tracking: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, image_protocol: ImageProtocol::Auto, graphics_disabled: false, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, term_name: Str::new(), term_version: Str::new(), sync_mode: SyncOutputMode::Auto, notify_override: None, force_explicit_width: None, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None }
}

impl Screen {
pub fn new(look: Look, cols: u16, rows: u16) -> Screen {
let cc: u16 = cols.min(MAX_TERM_COLS as u16);
let rr: u16 = rows.min(MAX_TERM_ROWS as u16);
let c = cc as u64;
let r = rr as u64;
let mut enc = new_encoder(false);
enc.rows_clamped = rows as u32 > MAX_TERM_ROWS;
encoder_follow(&mut enc, look);
let mut grid = new_grid(c, r);
grid.glyphs = look.glyphs;
grid.width_method = look.width_method;
Screen { dirty: true, grid, enc, look, caps: sc_caps_from_look(look), keys: decoder(), out: Bytes::with_capacity(sc_out_cap(c, r) as usize), cols: cc, rows: rr, drawn: None, rx: Bytes::with_capacity(TTY_RX_CAP as usize), fresh: true, esc_due: 0, inband: false, modes: Modes { want: 0, on: 0, preexisting: 0, tried: 0, kitty: 31, mouse: true, pixels_ok: false }, focused: true, trows: rr, last_block_truecolor: look.block_truecolor, last_force_truecolor: look.force_truecolor, last_force_hyperlink: look.force_hyperlink, fresh_report: false, pending_report: false, rx_observed: 0, inline: 0, out_snap: PresentSnap { col: 0, row: 0, pen_link: 0, area: 0, pal_pending_to: 0, pal_gen: 0, valid: false, inline: false, pos_known: false, cursor_known: false, cursor_shown: false, pal_on: false, depth: ColorDepth::Truecolor }, out_inline_rows: 0 }
}
}

impl Screen {
/// Builds a `Screen` retaining full `Caps` (multiplexer, remote isolation, version, and width/color overrides).
pub fn from_caps(caps: &Caps, theme: heme_ui_tokens::Theme, cols: u16, rows: u16) -> Screen {
let mut u = Screen::new(look_from_caps(caps, theme), cols, rows);
u.caps = caps.clone();
if caps.rep {
u.enc.rep = true;
}
if !caps.kitty_keyboard {
u.modes.kitty = 0;
}
u
}
}

pub(crate) fn sc_stamp(u: &Screen, rev: u64) -> Drawn {
Drawn { rev, look: look_key(u.look, u.cols as u64, u.rows as u64), hover: u.look.hover, ground: ground_stamp(u.look.ground) }
}

impl Screen {
/// Whether the frame stamp changed or the screen or encoder needs a repaint.
pub fn stale(&self, rev: u64) -> bool {
if self.dirty || self.enc.pal_dirty || self.enc.depth_dirty {
true
} else if let Some(value) = self.drawn {
value != sc_stamp(self, rev)
} else {
true
}
}
}

/// Resizes only the backing grid, encoder state, and output capacity when dimensions changed.
pub(crate) fn sc_resize_grid(u: &mut Screen, cols: u16, rows: u16) -> bool {
if cols != u.cols || rows != u.rows {
u.cols = cols;
u.rows = rows;
u.dirty = true;
resize(&mut u.grid, cols as u64, rows as u64);
encoder_forget(&mut u.enc);
bytes_reserve(&mut u.out, sc_out_cap(cols as u64, rows as u64));
true
} else {
false
}
}

/// Applies a clamped terminal size, updating `u.trows`, clamping grid rows to `u.inline`, and
/// scheduling `inline_area` when inline. Returns `true` if terminal or grid dimensions changed.
pub(crate) fn sc_apply_term_size(u: &mut Screen, cols: u16, rows: u16) -> bool {
u.enc.rows_clamped = rows as u32 > MAX_TERM_ROWS;
let cc: u16 = cols.min(MAX_TERM_COLS as u16);
let rr: u16 = rows.min(MAX_TERM_ROWS as u16);
let grid_rows: u16 = if u.inline == 0 {
rr
} else {
u.inline.min(rr)
};
let term_changed: bool = cc != u.cols || rr != u.trows;
let grid_changed: bool = sc_resize_grid(u, cc, grid_rows);
u.trows = rr;
if term_changed || grid_changed {
u.dirty = true;
if !grid_changed {
redraw(&mut u.grid, &mut u.enc);
}
if u.inline != 0 {
inline_area(&mut u.enc, grid_rows as u64);
}
true
} else {
false
}
}

impl Screen {
/// Follows the terminal to `cols` by `rows`; the next frame lays out at the new size and repaints
/// every cell (clamping grid height to `u.inline` and reserving `inline_area` when inline).
pub fn fit(&mut self, cols: u16, rows: u16) {
if sc_apply_term_size(self, cols, rows) {
self.inband = false;
self.drawn = None;
}
}
}

impl Screen {
/// Encodes `u.grid` into `u.out` when stale (revision, look, capability, resize, `dirty`, or
/// palette/depth invalidation), returning the bytes written (`0` when unchanged).
pub fn present(&mut self, rev: u64) -> u64 {
{ let look = self.look; encoder_follow(&mut self.enc, look) };
let stamp = sc_stamp(self, rev);
let drawn_stale: bool = match self.drawn {
Some(value) => value != stamp,
None => true,
};
if !self.dirty && !drawn_stale && !self.enc.pal_dirty && !self.enc.depth_dirty {
0
} else {
self.out_snap = snap_from_encoder(&self.enc);
let had_area: u16 = inline_area_u16(self.inline, &self.enc);
self.out.clear();
let _ = diff(&mut self.grid, &mut self.enc, &mut self.out);
self.out_inline_rows = had_area;
self.dirty = false;
self.drawn = Some(stamp);
self.out.len() as u64
}
}
}

impl Screen {
/// Earliest deadline the event loop's poll wait must wake by: the earlier of `deadline`
/// (`0` = wait forever) and any pending ambiguous-escape, reply, or paste deadline (`u.esc_due`).
pub fn wait_deadline(&self, deadline: u64) -> u64 {
cap_deadline(deadline, self.esc_due)
}
}

impl Screen {
/// The next key, click or report in what has arrived, `input` being the bytes of this read;
/// `None` when it is used up. Call `keys_from_start` before each read's first call (or
/// [[Screen.keys_from_host]] when `input` came from [[Host.read]]).
///
/// What the terminal says about itself is acted on here before the event is returned (a new
/// size, its colours, what it can do), so an app that ignores those events
/// still follows the terminal. A sequence cut short by the end of a read waits for its rest,
/// and is taken as it stands when its deadline passes.
pub fn read_event_at(&mut self, input: &[u8], now: u64) -> Event {
if self.fresh {
self.fresh = false;
ti_compact_stream(&mut self.keys, &mut self.rx, &mut self.rx_observed);
rt::push_bytes(&mut self.rx, input);
self.pending_report = self.fresh_report;
self.fresh_report = false;
}
let ev: Event = { let trusted_report = self.pending_report; ti_decode_step(&self.rx, &mut self.keys, &mut self.rx_observed, &mut self.esc_due, now, trusted_report) };
if (self.rx_observed >= self.rx.len() as u64 && self.keys.at >= self.rx.len() as u64) || matches!(ev, Event::Resize { inband, .. } if !inband) || matches!(ev, Event::None) {
self.pending_report = false;
}
if !matches!(ev, Event::None) {
sc_heard(self, ev);
}
ev
}
}

impl Screen {
/// Same as [[Screen.read_event_at]] using the monotonic clock (`std.perf.now_ns()`).
pub fn read_event(&mut self, input: &[u8]) -> Event {
self.read_event_at(input, now_ns())
}
}

impl Screen {
/// Starts a read: the next `read_event` takes its `input` as newly arrived. For bytes returned
/// by [[Host.read]] or [[Host.read_from]], call [[Screen.keys_from_host]] instead so synthesized
/// host reports stay distinct from raw terminal payload.
pub fn keys_from_start(&mut self) {
self.fresh = true;
self.fresh_report = false;
}
}

impl Screen {
/// Starts a read returned by `h.read`, preserving whether `h` synthesized a host report so
/// an in-band resize/resume emitted after `Host` expired a string cannot be swallowed by
/// clock skew, while raw terminal bytes containing the same escape stay untrusted.
pub fn keys_from_host(&mut self, h: &Host) {
self.fresh = true;
self.fresh_report = h.last_read_was_report();
}
}

impl Screen {
// --- Host integration ---
// A screen on a host's terminal: what the terminal says about itself, acted on as it is read.
// - A new size (`Event.Resize`) fits the screen and makes the next frame repaint every cell at
//   that size, inside one synchronized update where the terminal has them. It comes from the
//   terminal itself where it reports sizes (DEC mode 2048) and from the host at the
//   window-size signal; a change both report is acted on once.
// - Its answers to what `Host.open` asked set what the frames may use: synchronized updates
//   (DEC mode 2026), truecolour, links and its background (`Ground`), and the modes it has only
//   if it says so (`Modes`), which `Host.show` sets before the frame.
// - Focus in and out (`Event.Focus`) set `Screen.focused`; the event still reaches the app.
pub(crate) fn out_matches_palette(&self, pal_dirty_before: bool) -> bool {
let snap: PresentSnap = self.out_snap;
snap.valid && !snap.pal_on && ((snap.depth != ColorDepth::C256 && self.enc.depth != ColorDepth::C256) || (!pal_dirty_before && snap.depth == ColorDepth::C256 && self.enc.depth == ColorDepth::C256 && snap.pal_pending_to == self.enc.pal_pending_to))
}
}

impl Screen {
pub(crate) fn restore_out_snap(&mut self) {
let snap: PresentSnap = self.out_snap;
restore_encoder_from_snap(&mut self.enc, snap);
}
}

impl Screen {
pub(crate) fn clear_out_snap(&mut self) {
self.out_snap = PresentSnap { col: 0, row: 0, pen_link: 0, area: 0, pal_pending_to: 0, pal_gen: 0, valid: false, inline: false, pos_known: false, cursor_known: false, cursor_shown: false, pal_on: false, depth: ColorDepth::Truecolor };
}
}

pub(crate) fn inline_area_u16(inline: u16, e: &Encoder) -> u16 {
if inline > 0 && e.inline && e.area > 0 {
e.area.min(65535) as u16
} else {
0
}
}

impl Screen {
pub(crate) fn encoded_inline_rows(&self) -> u16 {
self.out_inline_rows
}
}

impl Screen {
pub(crate) fn set_out_inline_rows(&mut self, rows: u16) {
self.out_inline_rows = rows;
}
}

impl Host {
/// Sets the modes the terminal's answers allow, then writes the frame `present` made: `bytes` of
/// `u.out`, none for 0. Call it every turn, frame or not, so a late answer is acted on at once.
/// Returns false when the terminal is gone or an inline-row shrink update fails (after any already-written frame bytes).
pub fn show(&mut self, u: &mut Screen, bytes: u64) -> bool {
if !self.active {
return false;
}
let pal_dirty_before: bool = u.enc.pal_dirty;
let pal_gen_before: u64 = u.enc.pal_gen;
let need_pal: bool = palette_needs_sync(&u.enc);
let modes_ok: bool = self.apply(&mut u.modes);
let pal_ok: bool = modes_ok && (!need_pal || self.set_palette(&mut u.enc));
let mut n: u64 = bytes.min(u.out.len() as u64);
let ext_pal_changed: bool = u.out_snap.valid && u.out_snap.pal_gen != pal_gen_before;
if pal_ok && (need_pal || ext_pal_changed) {
invalidate(&mut u.grid);
u.drawn = None;
if !u.out_matches_palette(pal_dirty_before || ext_pal_changed) {
if n > 0 {
u.restore_out_snap();
u.out.clear();
let had_area: u16 = inline_area_u16(u.inline, &u.enc);
n = diff(&mut u.grid, &mut u.enc, &mut u.out);
u.set_out_inline_rows(had_area);
} else {
if u.out_snap.valid {
u.restore_out_snap();
}
u.out.clear();
u.set_out_inline_rows(0);
u.clear_out_snap();
}
}
}
if pal_ok && n > 0 {
let frame_rows: u16 = if u.inline > 0 && self.opts.inline > 0 {
u.encoded_inline_rows()
} else {
0
};
let prev_inline: u16 = self.inline_rows;
if frame_rows > prev_inline && !self.set_inline_rows(frame_rows) {
return false;
}
let full_frame: bool = n == u.out.len() as u64;
u.clear_out_snap();
let wrote_ok: bool = self.write(&(&u.out)[..n as usize]);
if wrote_ok && full_frame {
u.set_out_inline_rows(0);
if frame_rows > 0 && frame_rows < prev_inline && !self.set_inline_rows(frame_rows) {
return false;
}
}
wrote_ok
} else {
pal_ok
}
}
}

/// A new size, from the terminal (`inband`) or the host; whichever says it first is followed,
/// and the other, saying the same, changes nothing. An unchanged size still repaints after the
/// host's report when the terminal's own has not said that size: one signal can stand for a
/// size that left and came back, and the terminal has moved or cut what it showed.
///
/// Inline, the screen keeps its rows (fewer when the terminal has fewer), and any repaint first
/// erases the old frame and reserves the rows again (`inline_area`): a terminal that reflows
/// lines may have moved or wrapped it.
pub(crate) fn sc_resized(u: &mut Screen, cols: u32, rows: u32, inband: bool, resumed: bool) {
if cols > 0 && rows > 0 {
let clamped: bool = rows > MAX_TERM_ROWS;
let cc: u16 = cols.min(MAX_TERM_COLS) as u16;
let rr: u16 = rows.min(MAX_TERM_ROWS) as u16;
if cc != u.cols || rr != u.trows {
let _ = sc_apply_term_size(u, cc, rr);
if resumed {
u.enc.note_resume();
}
u.enc.rows_clamped = clamped;
u.inband = inband;
u.drawn = None;
} else if inband && !resumed {
u.enc.rows_clamped = clamped;
u.inband = true;
} else if resumed || !u.inband {
u.enc.rows_clamped = clamped;
if resumed {
invalidate(&mut u.grid);
u.enc.note_resume();
} else {
redraw(&mut u.grid, &mut u.enc);
}
u.drawn = None;
if u.inline != 0 {
let grid_rows: u16 = u.inline.min(rr);
inline_area(&mut u.enc, grid_rows as u64);
}
}
} else if resumed {
invalidate(&mut u.grid);
u.enc.note_resume();
u.drawn = None;
if u.inline != 0 {
{ let item_1__ = u.rows as u64; inline_area(&mut u.enc, item_1__) };
}
}
}

pub(crate) fn sc_ground(u: &mut Screen, light: bool, rgb: Option<u32>) {
if u.look.ground.follow {
u.look.theme = if light {
heme_ui_tokens::Theme::Light
} else {
heme_ui_tokens::Theme::Dark
};
u.look.ground = if let Some(value) = rgb {
u.look.ground.heard(value, u.look.theme, &u.enc.palette)
} else {
Ground { follow: true, rgb: None, tones: [0u32; 5], c256: [0u8; 5] }
};
}
}

pub(crate) fn sc_sync_caps_in(u: &mut Screen) {
u.caps.color = u.look.depth;
u.caps.glyphs = u.grid.glyphs;
u.caps.glyph_override = u.look.glyph_override;
u.caps.osc8 = u.look.links;
u.caps.bce = u.look.bce;
u.caps.explicit_cursor_pos = u.look.explicit_cursor_pos;
u.caps.width_method = u.look.width_method;
if u.look.block_truecolor != u.last_block_truecolor {
u.caps.in_screen = u.look.block_truecolor;
}
if u.look.force_truecolor != u.last_force_truecolor {
u.caps.force_truecolor = u.look.force_truecolor;
}
if u.look.force_hyperlink != u.last_force_hyperlink {
u.caps.force_hyperlink = u.look.force_hyperlink;
}
u.last_block_truecolor = u.look.block_truecolor;
u.last_force_truecolor = u.look.force_truecolor;
u.last_force_hyperlink = u.look.force_hyperlink;
}

pub(crate) fn sc_apply_caps(u: &mut Screen, changed: bool) {
let bce_changed: bool = u.look.bce != u.caps.bce || u.enc.bce != u.caps.bce;
u.look.bce = u.caps.bce;
u.enc.bce = u.caps.bce;
u.look.block_truecolor = u.caps.in_screen && !u.caps.force_truecolor;
u.look.force_truecolor = u.caps.force_truecolor;
u.look.force_hyperlink = u.caps.force_hyperlink;
u.last_block_truecolor = u.look.block_truecolor;
u.last_force_truecolor = u.look.force_truecolor;
u.last_force_hyperlink = u.look.force_hyperlink;
u.enc.rep = u.caps.rep;
if !u.caps.kitty_keyboard {
u.modes.kitty = 0;
}
if changed || bce_changed {
u.look.depth = u.caps.color;
u.look.links = u.caps.osc8;
u.look.glyphs = u.caps.glyphs;
u.look.explicit_cursor_pos = u.caps.explicit_cursor_pos;
u.look.width_method = u.caps.width_method;
u.grid.glyphs = u.caps.glyphs;
u.grid.width_method = u.caps.width_method;
{ let look = u.look; encoder_follow(&mut u.enc, look) };
redraw(&mut u.grid, &mut u.enc);
u.drawn = None;
}
}

/// Acts on what the terminal said about itself in `ev`.
pub(crate) fn sc_heard(u: &mut Screen, ev: Event) {
let resumed: bool = u.keys.resumed;
u.keys.resumed = false;
match ev {
Event::Resize { cols, rows, width: _, height: _, inband } => sc_resized(u, cols, rows, inband, resumed),
Event::Mode { mode, value } => {
encoder_on_mode(&mut u.enc, mode as u64, value as u64);
sc_sync_caps_in(u);
if u.caps.apply_event(ev) {
sc_apply_caps(u, true);
}
},
Event::Truecolor => {
sc_sync_caps_in(u);
if u.caps.apply_event(ev) {
sc_apply_caps(u, true);
}
},
Event::TermVersion { kind: _, major: _, minor: _, patch: _ } => {
sc_sync_caps_in(u);
let changed: bool = u.caps.apply_event(ev);
sc_apply_caps(u, changed);
},
Event::KittyFlags(_) | Event::DeviceAttrs => {
sc_sync_caps_in(u);
if u.caps.apply_event(ev) {
sc_apply_caps(u, true);
}
},
Event::Background { light, rgb } => sc_ground(u, light, rgb),
Event::Focus(gained) => {
u.focused = gained;
},
Event::Palette { slot: _, rgb: _ } => palette_heard(&mut u.enc, ev),
_ => {},
}
{ let form = u.keys.form; u.modes.hear(ev, form) }
}

// --- Terminal look and colours ---
/// A cell the pointer is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
pub col: u16,
pub row: u16,
}
rt::shown_piece!(Spot);
impl std::fmt::Display for Spot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "Spot {{ col: {}, row: {} }}", self.col, self.row)
}
}

/// How this terminal is drawn on: dark or light, its colour depth, whether it draws undercurl
/// (else undercurl falls back to a plain underline), whether it opens links (OSC 8; else a link is
/// only its ink and underline), where the pointer is, and whose colour the root surface is
/// (`Ground`: the theme's unless it follows the terminal's).
#[derive(Clone, Copy, Debug)]
pub struct Look {
pub theme: heme_ui_tokens::Theme,
pub depth: ColorDepth,
pub undercurl: bool,
pub links: bool,
pub bce: bool,
pub glyphs: Glyphs,
pub glyph_override: bool,
pub explicit_cursor_pos: bool,
pub width_method: heme_ui_tokens::WidthMethod,
pub block_truecolor: bool,
pub force_truecolor: bool,
pub force_hyperlink: Option<bool>,
pub hover: Option<Spot>,
pub ground: Ground,
}

/// A foreground and the attributes an ink draws with.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
pub fg: Color,
pub attr: Attr,
}

/// A surface's colour at the look's depth; at 16 colours the terminal's own ground, as `Base`
/// is at every depth on a ground that follows the terminal. At 256 colours returns `Color.Rgb`
/// so the encoder quantizes against the active/pending palette while leaving literal
/// `Color.Palette` indices untouched.
pub fn tone_color(look: Look, t: heme_ui_tokens::Tone) -> Color {
if look.ground.follow {
ground_tone(look, t)
} else {
let row = look.theme.tone(t);
match look.depth {
ColorDepth::Truecolor => hex_color(row.rgb),
ColorDepth::C256 => c256_color(row.c256),
ColorDepth::C16 => Color::Default,
ColorDepth::Mono => Color::Default,
}
}
}

/// An ink's colour and weight at the look's depth, with a run's `flags` on top. At 256 colours
/// returns `Color.Rgb` so the encoder quantizes against the active/pending palette.
pub fn ink_pen(look: Look, ink: heme_ui_tokens::Ink, flags: u16) -> Pen {
let row = look.theme.ink(ink);
let bold: u16 = if row.bold || (flags & heme_ui_tokens::ATTR_BOLD) != 0 {
ATTR_BOLD.bits
} else {
0
};
let italic: u16 = if row.italic || (flags & heme_ui_tokens::ATTR_ITALIC) != 0 {
ATTR_ITALIC.bits
} else {
0
};
let curl = (flags & heme_ui_tokens::ATTR_UNDERCURL) != 0;
let under: u16 = if (flags & heme_ui_tokens::ATTR_UNDERLINE) != 0 || (curl && !look.undercurl) {
ATTR_UNDERLINE.bits
} else if curl {
ATTR_UNDERCURL.bits
} else {
0
};
let strike: u16 = if (flags & heme_ui_tokens::ATTR_STRIKE) != 0 {
ATTR_STRIKE.bits
} else {
0
};
let bits = bold | italic | under | strike;
match look.depth {
ColorDepth::Truecolor => Pen { fg: hex_color(row.rgb), attr: Attr { bits } },
ColorDepth::C256 => Pen { fg: c256_color(row.c256), attr: Attr { bits } },
ColorDepth::C16 => match row.c16 {
heme_ui_tokens::Pen16::Default => Pen { fg: Color::Default, attr: Attr { bits } },
heme_ui_tokens::Pen16::Dim => Pen { fg: Color::Default, attr: Attr { bits: bits | ATTR_DIM.bits } },
heme_ui_tokens::Pen16::Ansi { n, bold: b } => Pen { fg: ansi(n), attr: Attr { bits: if b {
bits | ATTR_BOLD.bits
} else {
bits
} } },
},
ColorDepth::Mono => match row.c16 {
heme_ui_tokens::Pen16::Default => Pen { fg: Color::Default, attr: Attr { bits } },
heme_ui_tokens::Pen16::Dim => Pen { fg: Color::Default, attr: Attr { bits: bits | ATTR_DIM.bits } },
heme_ui_tokens::Pen16::Ansi { n: _, bold: b } => Pen { fg: Color::Default, attr: Attr { bits: if b {
bits | ATTR_BOLD.bits
} else {
bits
} } },
},
}
}

/// One step up the surface ladder, for a hovered box.
pub fn lift(t: heme_ui_tokens::Tone) -> heme_ui_tokens::Tone {
match t {
heme_ui_tokens::Tone::Sunken => heme_ui_tokens::Tone::Base,
heme_ui_tokens::Tone::Base => heme_ui_tokens::Tone::Raised,
heme_ui_tokens::Tone::Inherit => heme_ui_tokens::Tone::Raised,
heme_ui_tokens::Tone::Raised => heme_ui_tokens::Tone::Overlay,
heme_ui_tokens::Tone::Overlay => heme_ui_tokens::Tone::Selected,
heme_ui_tokens::Tone::Selected => heme_ui_tokens::Tone::Selected,
}
}

/// Packs theme, depth, undercurl, links, width method, BCE, glyphs, explicit cursor pos and grid size into `Drawn.look`.
pub(crate) fn look_key(look: Look, cols: u64, rows: u64) -> u64 {
let dark: u64 = if matches!(look.theme, heme_ui_tokens::Theme::Dark) {
1
} else {
0
};
let depth: u64 = match look.depth {
ColorDepth::Truecolor => 0,
ColorDepth::C256 => 1,
ColorDepth::C16 => 2,
ColorDepth::Mono => 3,
};
let curl: u64 = if look.undercurl {
1
} else {
0
};
let links: u64 = if look.links {
1
} else {
0
};
let wm: u64 = match look.width_method {
heme_ui_tokens::WidthMethod::Unicode => 0,
heme_ui_tokens::WidthMethod::Wcwidth => 1,
heme_ui_tokens::WidthMethod::NoZwj => 2,
heme_ui_tokens::WidthMethod::UnicodeWide => 3,
};
let bce: u64 = if look.bce {
1
} else {
0
};
let glyphs: u64 = match look.glyphs {
Glyphs::Octant => 0,
Glyphs::Block => 1,
Glyphs::Ascii => 2,
};
let ecp: u64 = if look.explicit_cursor_pos {
1
} else {
0
};
dark | (depth << 1) | (curl << 3) | (links << 4) | (wm << 5) | (bce << 7) | (glyphs << 8) | (ecp << 10) | ((cols & 0x1f_ffff) << 11) | (rows << 32)
}
