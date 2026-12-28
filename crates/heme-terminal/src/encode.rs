//! `pkg/terminal/encode.blood`.
use crate::*;

/// The DEC private mode number of synchronized output (BSU `CSI ? 2026 h`, ESU `CSI ? 2026 l`).
pub(crate) const MODE_SYNC: u64 = 2026;

/// What the terminal holds between frames, as far as the encoder knows: the SGR pen (`attr` bits
/// `0..8` and the packed `fg|bg` lane), the cursor position and visibility, and whether frames are
/// bracketed in DEC mode 2026. An unknown part is set once on the next frame, never reset per frame.
///
/// What the terminal can do is set by the caller, from the look and the probe's replies:
/// - `rep`: REP repeats the last printed character. Off until the terminal is known to do it.
/// - `bce`: an erase fills with the pen's background. When off, only blanks on the default
///   background are erased, with the pen on the default background, which is right either way.
/// - `lf`: LF moves down a row and keeps the column, as it does in raw mode (`OPOST` off), which
///   `Host` sets. Turn it off to write frames to a cooked terminal.
/// - `hard_scroll`: the terminal may scroll a band of rows itself (DECSTBM with SU or SD).
/// - `palette`: the 256 standard colours, which a colour finds its nearest in below truecolour.
#[derive(Clone, Debug)]
pub struct Encoder {
pub sync: bool,
pub rep: bool,
pub bce: bool,
pub lf: bool,
pub hard_scroll: bool,
/// True when the physical terminal has more rows than `MAX_TERM_ROWS` so row `g.rows - 1` is not the bottom.
pub rows_clamped: bool,
/// When true (tmux, GNU screen, Alacritty), emit explicit cursor placement after non-ASCII cells.
pub explicit_cursor_pos: bool,
pub stats: EncoderStats,
pub depth: ColorDepth,
pub palette: CapPalette,
pub has_frame: bool,
pub pen_known: bool,
pub pen_attr: u64,
pub pen_b: u64,
pub pos_known: bool,
pub col: u64,
pub row: u64,
pub cursor_known: bool,
pub cursor_shown: bool,
/// Whether the terminal opens links (OSC 8), and the slot of the link open now (0: none).
/// A frame closes any link it opened before it ends.
pub osc8: bool,
pub pen_link: u64,
/// Palette mode (`color_caps.blood`): the colours by slot from 16 (`pal_colors`) and the table
/// from colour to slot; `pal_on` once the terminal confirmed them, `pal_sent` once the host set
/// them, and the slot below which the host has registered a reset on exit.
pub pal_table: Vec<u64>,
pub color_cache: Vec<u64>,
pub pal_colors: Vec<u32>,
pub pal_on: bool,
pub pal_sent: bool,
pub pal_reset_to: u64,
/// Exclusive upper slot bound of palette slots currently live on the terminal (drops on
/// shrink or retirement to empty while `pal_reset_to` stays cumulative for exit teardown).
pub pal_set_to: u64,
/// Exclusive upper slot bound of palette entries whose OSC 4/104 state is unconfirmed.
pub pal_pending_to: u64,
/// Monotonic counter bumped on every successful `Host.set_palette` wire write.
pub pal_gen: u64,
pub pal_dirty: bool,
pub depth_dirty: bool,
pub pal_wait: Vec<u64>,
/// Inline mode (`encoder_inline`): the frame is the `rows` under the shell's prompt, its row 0
/// where the cursor stood, so every move is relative (never CUP or a scroll band, which are
/// screen rows), and a hidden cursor is parked at its top left between frames. `area`, when not
/// 0, is how many rows the next frame erases and reserves first (after a resize).
pub inline: bool,
pub area: u64,
}

/// An encoder that knows nothing about the terminal yet; `sync` comes from the DECRQM reply.
pub fn new_encoder(sync: bool) -> Encoder {
Encoder { sync, pen_known: false, pen_attr: 0, pen_b: 0, pos_known: false, col: 0, row: 0, cursor_known: false, cursor_shown: false, rep: false, bce: true, lf: true, hard_scroll: true, rows_clamped: false, explicit_cursor_pos: false, stats: EncoderStats { frames: 0, frames_skipped: 0, bytes: 0, cells: 0, cell_bytes: 0, move_cup: 0, move_cuf: 0, move_cub: 0, move_cuu: 0, move_cud: 0, move_cr: 0, move_lf: 0, move_bs: 0, move_through: 0, through_cells: 0, move_bytes: 0, sgr: 0, sgr_resets: 0, sgr_bytes: 0, erase_el: 0, erase_ech: 0, erase_cells: 0, erase_bytes: 0, rep: 0, rep_cells: 0, rep_bytes: 0, scrolls: 0, scroll_lines: 0, scroll_bytes: 0, scroll_searches: 0, links: 0, link_bytes: 0, sync_bytes: 0, cursor_bytes: 0 }, depth: ColorDepth::Truecolor, palette: cap_palette(), has_frame: false, osc8: false, pen_link: 0, pal_table: Vec::new(), color_cache: tg_make_u64_buf(512, 0), pal_colors: Vec::new(), pal_on: false, pal_sent: false, pal_reset_to: 0, pal_set_to: 0, pal_pending_to: 0, pal_gen: 0, pal_dirty: false, depth_dirty: false, pal_wait: Vec::new(), inline: false, area: 0 }
}

/// Draws from where the cursor stands, at the left edge of the first of the rows
/// `Host.open_options(HostOptions { inline, .. })` reserved, as their top left (`Encoder.inline`).
pub fn encoder_inline(e: &mut Encoder) {
e.inline = true;
e.hard_scroll = false;
e.pos_known = true;
e.col = 0;
e.row = 0;
}

/// Inline mode: the next frame first goes back to the top left, erases everything below and
/// makes sure `rows` rows are there under it (clamped to `GRID_MAX_DIM`), scrolling the screen up
/// where they are not. For a new size, which the terminal may have reflowed or cut the frame to.
/// Direct `Host` callers (outside `Host.show` and `tui.Runtime.flush`) should pair this with
/// `Host.set_inline_rows` so crash and exit teardown matches the resized height.
pub fn inline_area(e: &mut Encoder, rows: u64) {
e.area = rows.min(GRID_MAX_DIM);
}

/// The bytes `inline_area` asked for: to the top left by CR and CUU (the cursor's row is known
/// even when its column is not), SGR reset so the erase and the new rows are blank, ED below,
/// `rows - 1` LFs and back up, and DECSC there, which the exit's DECRC returns to.
pub(crate) fn td_area(e: &mut Encoder, out: &mut Bytes) {
let from: u64 = out.len() as u64;
let area: u64 = e.area.min(GRID_MAX_DIM);
rt::push_byte(out, 13);
if e.row > 0 {
td_csi_n(out, e.row, b'A');
}
rt::push_bytes(out, "\u{1b}[0m\u{1b}[J".as_bytes());
if area > 1 {
out.resize((out.len() as u64 + (area - 1)) as usize, 10);
td_csi_n(out, area - 1, b'A');
}
rt::push_bytes(out, "\u{1b}7".as_bytes());
e.stats.erase_bytes = e.stats.erase_bytes + (out.len() as u64 - from);
e.area = 0;
e.pen_known = false;
e.pos_known = true;
e.col = 0;
e.row = 0;
}

/// Takes the look's colour depth, links and background-erase support: the encoder never keeps
/// its own idea of them. `Caps.bce` reaches `Encoder.bce` through `Look.bce`.
pub fn encoder_follow(e: &mut Encoder, look: Look) {
if e.depth != look.depth || e.osc8 != look.links {
e.pen_known = false;
if e.has_frame {
e.depth_dirty = true;
}
}
e.depth = look.depth;
e.osc8 = look.links;
e.bce = look.bce;
e.explicit_cursor_pos = look.explicit_cursor_pos;
}

/// Forgets the pen, cursor position and visibility (after a resize, a suspend, or anything else
/// that wrote to the terminal behind the encoder's back).
pub fn encoder_forget(e: &mut Encoder) {
e.pen_known = false;
e.pos_known = false;
e.cursor_known = false;
}

impl Encoder {
/// Forgets terminal tracking after `SIGTSTP`/`SIGCONT` resume and resets the tracked inline
/// cursor row to `0`, because `std/rt/term_exit/` replays the inline reservation (`on_bytes`) ending at
/// row 0 (so `td_area` does not emit `CSI <row> A` upward into scrollback).
pub fn note_resume(&mut self) {
encoder_forget(self);
self.col = 0;
self.row = 0;
}
}

/// Applies a DECRQM reply (`Event.Mode`): mode 2026 turns frame bracketing on for values
/// 1 (set), 2 (reset) and 3 (permanently set); 0 (unknown) and 4 (permanently reset) turn it off.
pub fn encoder_on_mode(e: &mut Encoder, mode: u64, value: u64) {
if mode == MODE_SYNC {
e.sync = sync_supported(value);
}
}

pub(crate) fn sync_supported(value: u64) -> bool {
value >= 1 && value <= 3
}

/// Forces a full redraw: every cell is rewritten and the pen and cursor are set again.
pub fn redraw(g: &mut Grid, e: &mut Encoder) {
invalidate(g);
encoder_forget(e);
}

/// Output capacity that holds a frame rewriting every cell with its own truecolor SGR and a CUP
/// (64 B a cell), so a preallocated `Bytes` of this size never grows; pooled clusters longer than
/// 4 bytes on most cells can still exceed it.
pub fn frame_capacity(cols: u64, rows: u64) -> u64 {
let cells: u64 = tg_cells(cols, rows);
if cells > (0xffff_ffff_ffff_ffff - 64) / 64 {
0xffff_ffff_ffff_ffff
} else {
cells * 64 + 64
}
}

pub(crate) fn td_csi(out: &mut Bytes) {
rt::push_byte(out, 27);
rt::push_byte(out, 91);
}

/// Appends `n` in decimal. Nearly every number in a frame is a color channel, a row or a column,
/// so up to three digits are formatted on the stack without zero-filling `out`.
#[inline]
pub(crate) fn td_decimal(out: &mut Bytes, n: u64) {
if n < 10 {
rt::push_byte(out, (48 + n) as u8);
} else if n < 1000 {
let mut tmp: [u8; 3] = [0u8; 3];
let k: u64 = td_digits_at(&mut tmp, 0, n);
rt::push_bytes(out, &tmp[..k as usize]);
} else {
rt::bytes::bytes_::push_u64(out, n);
}
}

/// Appends DEC private mode set (`CSI ? n h`) or reset (`CSI ? n l`).
pub fn write_private_mode(out: &mut Bytes, mode: u64, on: bool) {
td_csi(out);
rt::push_byte(out, 63);
td_decimal(out, mode);
rt::push_byte(out, if on {
104
} else {
108
});
}

/// DECSCUSR cursor shape (`CSI <0..6> SP q`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorShape {
Default,
BlockBlink,
Block,
UnderlineBlink,
Underline,
BarBlink,
Bar,
}
rt::shown_piece!(CursorShape);
impl std::fmt::Display for CursorShape {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
CursorShape::Default => f.write_str("CursorShape.Default"),
CursorShape::BlockBlink => f.write_str("CursorShape.BlockBlink"),
CursorShape::Block => f.write_str("CursorShape.Block"),
CursorShape::UnderlineBlink => f.write_str("CursorShape.UnderlineBlink"),
CursorShape::Underline => f.write_str("CursorShape.Underline"),
CursorShape::BarBlink => f.write_str("CursorShape.BarBlink"),
CursorShape::Bar => f.write_str("CursorShape.Bar"),
}
}
}

/// Appends DECSCUSR (`CSI <code> SP q`), `0..6` in `CursorShape` order.
pub fn write_cursor_shape(out: &mut Bytes, shape: CursorShape) {
let code: u64 = match shape {
CursorShape::Default => 0,
CursorShape::BlockBlink => 1,
CursorShape::Block => 2,
CursorShape::UnderlineBlink => 3,
CursorShape::Underline => 4,
CursorShape::BarBlink => 5,
CursorShape::Bar => 6,
};
td_csi(out);
td_decimal(out, code);
rt::push_byte(out, 32);
rt::push_byte(out, 113);
}

/// Maximum raw payload bytes per GNU screen DCS passthrough chunk (matches OpenTUI).
pub const SCREEN_PASSTHROUGH_CHUNK: u64 = 252;

/// Wraps `raw` for multiplexer passthrough: unchanged for `Mux.None` / `Mux.Zellij`, one
/// `ESC P tmux; ... ESC \\` envelope with doubled ESC bytes for `Mux.Tmux`, and
/// `SCREEN_PASSTHROUGH_CHUNK`-byte `ESC P ... ESC \\` chunks for `Mux.Screen` without splitting a
/// trailing ESC across a chunk boundary.
pub fn write_passthrough(out: &mut Bytes, raw: &[u8], mux: Mux) {
match mux {
Mux::Tmux => {
bytes_reserve(out, raw.len() as u64 + 9);
rt::push_bytes(out, "\u{1b}Ptmux;".as_bytes());
let mut at: u64 = 0;
while at < raw.len() as u64 {
let hit: u64 = rt::bytes::find_byte(raw, at, raw.len() as u64, 27);
if hit > at {
rt::push_bytes(out, &raw[at as usize..hit as usize]);
}
if hit >= raw.len() as u64 {
break;
}
rt::push_bytes(out, "\u{1b}\u{1b}".as_bytes());
at = hit + 1;
}
rt::push_bytes(out, "\u{1b}\\".as_bytes());
},
Mux::Screen => {
if raw.is_empty() {
return;
}
let mut at: u64 = 0;
while at < raw.len() as u64 {
let rem: u64 = raw.len() as u64 - at;
let mut take: u64 = if rem > SCREEN_PASSTHROUGH_CHUNK {
SCREEN_PASSTHROUGH_CHUNK
} else {
rem
};
if take > 1 && at + take < raw.len() as u64 && raw[(at + take - 1) as usize] == 27 {
take = take - 1;
}
rt::push_bytes(out, "\u{1b}P".as_bytes());
rt::push_bytes(out, &raw[at as usize..(at + take) as usize]);
rt::push_bytes(out, "\u{1b}\\".as_bytes());
at = at + take;
}
},
_ => rt::push_bytes(out, raw),
}
}

/// Appends OSC 12 cursor color (`ESC ] 12 ; #rrggbb BEL`).
pub fn write_cursor_color(out: &mut Bytes, r: u8, g: u8, b: u8) {
rt::push_bytes(out, "\u{1b}]12;#".as_bytes());
rt::bytes::bytes_::push_hex(out, r as u64, 2, Case::Lower);
rt::bytes::bytes_::push_hex(out, g as u64, 2, Case::Lower);
rt::bytes::bytes_::push_hex(out, b as u64, 2, Case::Lower);
rt::push_byte(out, 7);
}

/// Appends OSC 112 cursor color reset (`ESC ] 112 BEL`).
pub fn write_cursor_color_reset(out: &mut Bytes) {
rt::push_bytes(out, "\u{1b}]112\u{7}".as_bytes());
}

/// Appends OSC 66 explicit-width text (`ESC ] 66 ; w=N ; text ST`), clamping `w` to 7 and padding
/// with trailing spaces when `width > 7` (kitty/foot contract).
pub fn write_explicit_width(out: &mut Bytes, width: u32, text: &str) {
let clamped: u64 = if width > 7 {
7
} else {
width as u64
};
rt::push_bytes(out, "\u{1b}]66;w=".as_bytes());
td_decimal(out, clamped);
rt::push_byte(out, b';');
push_sanitized(out, text, false);
rt::push_bytes(out, "\u{1b}\\".as_bytes());
if width > 7 {
out.resize((out.len() as u64 + (width - 7) as u64) as usize, 32);
}
}

pub(crate) fn tenc_push_notify_text(out: &mut Bytes, s: &str, replace_semi: bool, ascii_only: bool) {
let mut i: u64 = 0;
while i < s.len() as u64 {
let d: Decoded = rt::text::decode_char(s, i);
let c: u32 = d.c;
let is_ctrl: bool = c < 32 || c == 127 || (c >= 0x80 && c <= 0x9F);
if is_ctrl || (ascii_only && c >= 0x80) || (replace_semi && c == 59) {
rt::push_byte(out, b' ');
} else {
rt::push_bytes(out, (&s[i as usize..(i + d.len) as usize]).as_bytes());
}
i = i + d.len;
}
}

pub(crate) fn tenc_push_osc99_chunk(out: &mut Bytes, id: u64, kind: &str, payload: &str, done: bool, end: &str) {
let mut b64: Str = Str::new();
{
let raw = payload.as_bytes();
rt::enc::push_base64(&mut b64, raw, raw.len() as u64, Base64::Standard);
}
rt::push_bytes(out, "\u{1b}]99;i=blood-".as_bytes());
td_decimal(out, id);
rt::push_bytes(out, ":p=".as_bytes());
rt::push_bytes(out, kind.as_bytes());
rt::push_bytes(out, (if done {
":e=1:d=1;"
} else {
":e=1:d=0;"
}).as_bytes());
rt::push_bytes(out, b64.as_bytes());
rt::push_bytes(out, end.as_bytes());
}

/// Appends a sanitized desktop notification (`OSC 9`, `OSC 777`, or `OSC 99`) wrapped for `mux`.
/// Replaces C0/DEL/C1 controls (and `;` in OSC 777) with spaces, degrades non-ASCII to spaces
/// inside GNU screen (which truncates wide scalars to their low byte), and prepends a space when
/// OSC 9 text starts with an ASCII digit so ConEmu-compatible parsers do not treat it as a command.
pub fn write_notification(out: &mut Bytes, proto: NotifyProto, mux: Mux, title: &str, body: &str, id: u64) -> bool {
if matches!(proto, NotifyProto::None) {
return false;
}
let end: &str = if matches!(mux, Mux::Screen) {
"\u{7}"
} else {
"\u{1b}\\"
};
let ascii: bool = matches!(mux, Mux::Screen);
let mut raw: Bytes = Bytes::with_capacity(title.len() + body.len() + 64);
match proto {
NotifyProto::None => return false,
NotifyProto::Osc99 => {
if !title.is_empty() {
tenc_push_osc99_chunk(&mut raw, id, "title", title, false, end);
}
tenc_push_osc99_chunk(&mut raw, id, "body", body, true, end);
},
NotifyProto::Osc777 => {
rt::push_bytes(&mut raw, "\u{1b}]777;notify;".as_bytes());
tenc_push_notify_text(&mut raw, title, true, ascii);
rt::push_byte(&mut raw, b';');
tenc_push_notify_text(&mut raw, body, true, ascii);
rt::push_bytes(&mut raw, end.as_bytes());
},
NotifyProto::Osc9 => {
let lead: &str = if !title.is_empty() {
title
} else {
body
};
let starts_digit: bool = !lead.is_empty() && lead.as_bytes()[0] >= 48 && lead.as_bytes()[0] <= 57;
rt::push_bytes(&mut raw, (if starts_digit {
"\u{1b}]9; "
} else {
"\u{1b}]9;"
}).as_bytes());
if !title.is_empty() {
tenc_push_notify_text(&mut raw, title, false, ascii);
rt::push_bytes(&mut raw, ": ".as_bytes());
}
tenc_push_notify_text(&mut raw, body, false, ascii);
rt::push_bytes(&mut raw, end.as_bytes());
},
}
write_passthrough(out, &raw, mux);
true
}

/// Appends OSC 2 (window title) with `title` sanitized through `push_sanitized`, terminated by
/// ST, so no control or escape can end the string or inject another sequence.
pub fn write_title(out: &mut Bytes, title: &str) {
rt::push_bytes(out, "\u{1b}]2;".as_bytes());
push_sanitized(out, title, false);
rt::push_bytes(out, "\u{1b}\\".as_bytes());
}

/// OSC 9;4 progress state and percentage (`0..100` on the wire).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgressState {
Hidden,
Normal(u8),
Error(u8),
Indeterminate,
Paused(u8),
}
rt::shown_piece!(ProgressState);
impl std::fmt::Display for ProgressState {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ProgressState::Hidden => f.write_str("ProgressState.Hidden"),
ProgressState::Normal(v0) => write!(f, "ProgressState.Normal {{ pct: {} }}", v0),
ProgressState::Error(v0) => write!(f, "ProgressState.Error {{ pct: {} }}", v0),
ProgressState::Indeterminate => f.write_str("ProgressState.Indeterminate"),
ProgressState::Paused(v0) => write!(f, "ProgressState.Paused {{ pct: {} }}", v0),
}
}
}

pub(crate) fn tenc_progress_pct(pct: u8) -> u64 {
let p: u64 = pct as u64;
if p > 100 {
100
} else {
p
}
}

/// Appends OSC 9;4 (progress state and percent) terminated by ST, clamping percentages to 100.
pub fn write_progress(out: &mut Bytes, state: ProgressState) {
let st: u64 = match state {
ProgressState::Hidden => 0,
ProgressState::Normal(_) => 1,
ProgressState::Error(_) => 2,
ProgressState::Indeterminate => 3,
ProgressState::Paused(_) => 4,
};
let pct: u64 = match state {
ProgressState::Hidden => 0,
ProgressState::Indeterminate => 0,
ProgressState::Normal(pct) => tenc_progress_pct(pct),
ProgressState::Error(pct) => tenc_progress_pct(pct),
ProgressState::Paused(pct) => tenc_progress_pct(pct),
};
rt::push_bytes(out, "\u{1b}]9;4;".as_bytes());
td_decimal(out, st);
rt::push_byte(out, 59);
td_decimal(out, pct);
rt::push_bytes(out, "\u{1b}\\".as_bytes());
}

pub(crate) fn td_param(out: &mut Bytes, first: &mut bool, n: u64) {
if !*first {
rt::push_byte(out, 59);
}
td_decimal(out, n);
*first = false;
}

/// Nearest xterm-256 or ANSI-16 index for 24-bit RGB `raw`, memoized in `e.color_cache` (512
/// direct-mapped slots allocated with `Encoder`; `0` means empty).
/// When unconfirmed OSC 4/104 slots consume the entire 6x6x6 cube (`start >= 232`) or leave a
/// single candidate slot, ANSI-16 (`0..16`) joins the remaining untouched slots so narrow
/// grayscale tails (such as `[255, 256)` with 239 pending colors) cannot collapse foreground and
/// background together. Ties keep the fixed xterm slot over themed ANSI-16.
pub(crate) fn td_color_nearest(e: &mut Encoder, raw: u32, is_c16: bool) -> u8 {
let has_cache: bool = e.color_cache.len() == 512;
let tag: u64 = (((raw & 0xffffff) as u64) << 1) | (if is_c16 {
1
} else {
0
});
let want: u64 = tag.wrapping_add(1) << 8;
let slot: u64 = (tag.wrapping_mul(2654435761) >> 23) & 511;
if has_cache {
let hit: u64 = e.color_cache[slot as usize];
if (hit & !255) == want {
return (hit & 255) as u8;
}
}
let target: CapLab = cap_lab(raw);
let lim: u64 = (e.palette.entries.len() as u64).min(256);
let start: u64 = if e.pal_pending_to > PALETTE_FIRST {
e.pal_pending_to
} else {
PALETTE_FIRST
};
let idx: u8 = if is_c16 || start >= lim {
cap_nearest(&e.palette, target, 0, PALETTE_FIRST)
} else {
let best: u8 = cap_nearest(&e.palette, target, start, lim);
if start >= PALETTE_GRAY_FIRST || lim.wrapping_sub(start) < 2 {
let ansi_idx: u8 = cap_nearest(&e.palette, target, 0, PALETTE_FIRST);
let ai: u64 = ansi_idx as u64;
let bi: u64 = best as u64;
let use_ansi: bool = ai < lim && bi < lim && cap_dist2(target, e.palette.entries[ai as usize]) < cap_dist2(target, e.palette.entries[bi as usize]);
if use_ansi {
ansi_idx
} else {
best
}
} else {
best
}
};
if has_cache {
e.color_cache[slot as usize] = want | idx as u64;
}
idx
}

/// SGR parameters for one packed color word: `39`/`49`, `30+i`/`40+i`, `90+i`/`100+i`,
/// `38;5;n`/`48;5;n` or `38;2;r;g;b`/`48;2;r;g;b`. Literal `Color.Palette` and `Color.Ansi`
/// indices pass through unchanged on `C256`/`Truecolor`; semantic theme and ground colours arrive
/// as `Color.Rgb` so they quantize against the active/pending palette.
pub(crate) fn td_color_params(out: &mut Bytes, first: &mut bool, e: &mut Encoder, raw: u32, bg: bool) {
let base: u64 = if bg {
40
} else {
30
};
if e.depth == ColorDepth::Mono {
td_param(out, first, base + 9);
return;
}
let slot: u64 = if e.pal_on && e.depth != ColorDepth::C16 && (raw >> 24) == COLOR_TAG_RGB {
palette_slot(e, raw & 0xffffff)
} else {
0
};
if slot != 0 {
td_param(out, first, base + 8);
td_param(out, first, 5);
td_param(out, first, slot);
return;
}
if (raw >> 24) == COLOR_TAG_RGB && e.depth == ColorDepth::Truecolor {
td_rgb_params(out, first, base, raw);
return;
}
let c: Color = unpack_color(raw);
let wire: Color = match c {
Color::Default => c,
Color::Rgb { r: _, g: _, b: _ } => match e.depth {
ColorDepth::Mono => Color::Default,
ColorDepth::Truecolor => c,
ColorDepth::C256 => palette(td_color_nearest(e, raw, false)),
ColorDepth::C16 => ansi(td_color_nearest(e, raw, true)),
},
_ => {
let idx: u8 = (raw & 255) as u8;
if idx < 16 && (matches!(c, Color::Ansi(_)) || e.depth == ColorDepth::C16) {
ansi(idx)
} else if e.depth == ColorDepth::C16 {
let ii: u64 = idx as u64;
let target: CapLab = if ii < e.palette.entries.len() as u64 {
e.palette.entries[ii as usize]
} else {
cap_lab(cap_rgb(idx as u32))
};
ansi(cap_nearest(&e.palette, target, 0, 16))
} else {
palette(idx)
}
},
};
match wire {
Color::Default => td_param(out, first, base + 9),
Color::Ansi(idx) => td_param(out, first, base + idx as u64 + (if idx < 8 {
0
} else {
52
})),
Color::Palette(idx) => {
td_param(out, first, base + 8);
td_param(out, first, 5);
td_param(out, first, idx as u64);
},
Color::Rgb { .. } => td_rgb_params(out, first, base, raw),
}
}

/// ASCII digit pairs `"00"`..`"99"`, indexed `2 * n` and `2 * n + 1`.
pub(crate) const TD_DIGITS2: [u8; 200] = [48, 48, 48, 49, 48, 50, 48, 51, 48, 52, 48, 53, 48, 54, 48, 55, 48, 56, 48, 57, 49, 48, 49, 49, 49, 50, 49, 51, 49, 52, 49, 53, 49, 54, 49, 55, 49, 56, 49, 57, 50, 48, 50, 49, 50, 50, 50, 51, 50, 52, 50, 53, 50, 54, 50, 55, 50, 56, 50, 57, 51, 48, 51, 49, 51, 50, 51, 51, 51, 52, 51, 53, 51, 54, 51, 55, 51, 56, 51, 57, 52, 48, 52, 49, 52, 50, 52, 51, 52, 52, 52, 53, 52, 54, 52, 55, 52, 56, 52, 57, 53, 48, 53, 49, 53, 50, 53, 51, 53, 52, 53, 53, 53, 54, 53, 55, 53, 56, 53, 57, 54, 48, 54, 49, 54, 50, 54, 51, 54, 52, 54, 53, 54, 54, 54, 55, 54, 56, 54, 57, 55, 48, 55, 49, 55, 50, 55, 51, 55, 52, 55, 53, 55, 54, 55, 55, 55, 56, 55, 57, 56, 48, 56, 49, 56, 50, 56, 51, 56, 52, 56, 53, 56, 54, 56, 55, 56, 56, 56, 57, 57, 48, 57, 49, 57, 50, 57, 51, 57, 52, 57, 53, 57, 54, 57, 55, 57, 56, 57, 57];

/// Writes `n` (under 1000) in decimal at `p` of `dst` and returns the index after it.
#[inline]
pub(crate) fn td_digits_at(dst: &mut [u8], p: u64, n: u64) -> u64 {
if n < 10 {
dst[p as usize] = 48u64.wrapping_add(n) as u8;
p.wrapping_add(1)
} else if n < 100 {
let k: u64 = n << 1;
dst[p as usize] = TD_DIGITS2[k as usize];
dst[p.wrapping_add(1) as usize] = TD_DIGITS2[k.wrapping_add(1) as usize];
p.wrapping_add(2)
} else {
let hi: u64 = n.wrapping_mul(5243) >> 19;
let rem: u64 = n.wrapping_sub(hi.wrapping_mul(100)) << 1;
dst[p as usize] = 48u64.wrapping_add(hi) as u8;
dst[p.wrapping_add(1) as usize] = TD_DIGITS2[rem as usize];
dst[p.wrapping_add(2) as usize] = TD_DIGITS2[rem.wrapping_add(1) as usize];
p.wrapping_add(3)
}
}

/// `38;2;r;g;b` or `48;2;r;g;b` (`base` 30 or 40), at most 17 bytes with its separator, formatted
/// into a stack buffer and appended without zero-filling `out`.
pub(crate) fn td_rgb_params(out: &mut Bytes, first: &mut bool, base: u64, raw: u32) {
let mut tmp: [u8; 17] = [0u8; 17];
let n: u64 = td_rgb_at(&mut tmp, 0, !*first, base, raw);
rt::push_bytes(out, &tmp[..n as usize]);
*first = false;
}

/// Attribute bits reset together by SGR `22` (bold | dim), derived from `ui.tokens.ATTR_*`.
pub(crate) const TD_ATTR_INTENSITY_MASK: u64 = (heme_ui_tokens::ATTR_BOLD | heme_ui_tokens::ATTR_DIM) as u64;

/// Attribute bits reset together by SGR `24` (underline | undercurl), derived from `ui.tokens.ATTR_*`.
pub(crate) const TD_ATTR_UNDERLINE_MASK: u64 = (heme_ui_tokens::ATTR_UNDERLINE | heme_ui_tokens::ATTR_UNDERCURL) as u64;

/// SGR code that resets bold and dim together.
pub(crate) const TD_SGR_RESET_INTENSITY: u64 = 22;

/// SGR code that resets underline and undercurl together.
pub(crate) const TD_SGR_RESET_UNDERLINE: u64 = 24;

pub(crate) fn td_attr_params(out: &mut Bytes, first: &mut bool, bits: u64, off: bool) {
if bits == 0 {
return;
}
if off {
if (bits & TD_ATTR_INTENSITY_MASK) != 0 {
td_param(out, first, TD_SGR_RESET_INTENSITY);
}
if (bits & heme_ui_tokens::ATTR_ITALIC as u64) != 0 {
td_param(out, first, 23);
}
if (bits & TD_ATTR_UNDERLINE_MASK) != 0 {
td_param(out, first, TD_SGR_RESET_UNDERLINE);
}
if (bits & heme_ui_tokens::ATTR_REVERSE as u64) != 0 {
td_param(out, first, 27);
}
if (bits & heme_ui_tokens::ATTR_STRIKE as u64) != 0 {
td_param(out, first, 29);
}
return;
}
if (bits & heme_ui_tokens::ATTR_BOLD as u64) != 0 {
td_param(out, first, 1);
}
if (bits & heme_ui_tokens::ATTR_DIM as u64) != 0 {
td_param(out, first, 2);
}
if (bits & heme_ui_tokens::ATTR_ITALIC as u64) != 0 {
td_param(out, first, 3);
}
if (bits & heme_ui_tokens::ATTR_UNDERLINE as u64) != 0 {
td_param(out, first, 4);
}
if (bits & heme_ui_tokens::ATTR_REVERSE as u64) != 0 {
td_param(out, first, 7);
}
if (bits & heme_ui_tokens::ATTR_STRIKE as u64) != 0 {
td_param(out, first, 9);
}
if (bits & heme_ui_tokens::ATTR_UNDERCURL as u64) != 0 {
if !*first {
rt::push_byte(out, 59);
}
rt::push_bytes(out, "4:3".as_bytes());
*first = false;
}
}

/// `b` packed lanes as the pen takes them: Mono drops every color to the default background.
pub(crate) fn tenc_wire_b_mono(mono: bool, b: u64) -> u64 {
if mono {
BLANK_B
} else {
b
}
}

/// `b` packed lanes as the pen takes them, from `e.depth`.
pub(crate) fn tenc_wire_b(e: &Encoder, b: u64) -> u64 {
tenc_wire_b_mono(e.depth == ColorDepth::Mono, b)
}

/// Delta parameters from the pen `(pen_attr, pen_b)` to `(attr, b)`: attribute offs (re-adding
/// bold/dim when `22` cleared both and underline/undercurl when `24` cleared both), attribute
/// ons, then each color word that changed.
pub(crate) fn td_sgr_delta(out: &mut Bytes, e: &mut Encoder, attr: u64, b: u64) {
let mut first: bool = true;
let wb: u64 = tenc_wire_b(e, b);
let pen_b: u64 = { let item_4__ = e.pen_b; tenc_wire_b(e, item_4__) };
let removed: u64 = e.pen_attr & !attr;
td_attr_params(out, &mut first, removed, true);
let readd: u64 = (if (removed & TD_ATTR_INTENSITY_MASK) != 0 {
attr & TD_ATTR_INTENSITY_MASK
} else {
0
}) | (if (removed & TD_ATTR_UNDERLINE_MASK) != 0 {
attr & TD_ATTR_UNDERLINE_MASK
} else {
0
});
td_attr_params(out, &mut first, (attr & !e.pen_attr) | readd, false);
let fg: u32 = unpack_fg_raw(wb);
let bg: u32 = unpack_bg_raw(wb);
if fg != unpack_fg_raw(pen_b) {
td_color_params(out, &mut first, e, fg, false);
}
if bg != unpack_bg_raw(pen_b) {
td_color_params(out, &mut first, e, bg, true);
}
}

/// Reset parameters: `0`, every attribute on, then each non-default color word.
pub(crate) fn td_sgr_reset(out: &mut Bytes, e: &mut Encoder, attr: u64, b: u64) {
let mut first: bool = true;
let wb: u64 = tenc_wire_b(e, b);
td_param(out, &mut first, 0);
td_attr_params(out, &mut first, attr, false);
let fg: u32 = unpack_fg_raw(wb);
let bg: u32 = unpack_bg_raw(wb);
if fg != 0 {
td_color_params(out, &mut first, e, fg, false);
}
if bg != 0 {
td_color_params(out, &mut first, e, bg, true);
}
}

/// `38;2;r;g;b` (or `48;..`, `base` 30 or 40) for packed truecolour `raw` at `p` of `dst`, after a
/// `;` when `sep`; returns the index after it (at most 17 bytes on).
#[inline]
pub(crate) fn td_rgb_at(dst: &mut [u8], p: u64, sep: bool, base: u64, raw: u32) -> u64 {
let q: u64 = if sep {
dst[p as usize] = 59;
p + 1
} else {
p
};
dst[q as usize] = (48 + base / 10) as u8;
dst[(q + 1) as usize] = 56;
dst[(q + 2) as usize] = 59;
dst[(q + 3) as usize] = 50;
dst[(q + 4) as usize] = 59;
let r: u64 = td_digits_at(dst, q + 5, ((raw >> 16) & 255) as u64);
dst[r as usize] = 59;
let g: u64 = td_digits_at(dst, r + 1, ((raw >> 8) & 255) as u64);
dst[g as usize] = 59;
td_digits_at(dst, g + 1, (raw & 255) as u64)
}

/// One colour of `td_sgr_rgb`: `38;5;n` (`base` 30, or `48;..`) when palette slot `slot` holds it,
/// else `38;2;r;g;b`; at most 17 bytes on.
#[inline]
pub(crate) fn td_pen_color_at(dst: &mut [u8], p: u64, sep: bool, base: u64, raw: u32, slot: u64) -> u64 {
if slot == 0 {
td_rgb_at(dst, p, sep, base, raw)
} else {
let q: u64 = if sep {
dst[p as usize] = 59;
p + 1
} else {
p
};
dst[q as usize] = (48 + base / 10) as u8;
dst[(q + 1) as usize] = 56;
dst[(q + 2) as usize] = 59;
dst[(q + 3) as usize] = 53;
dst[(q + 4) as usize] = 59;
td_digits_at(dst, q + 5, slot)
}
}

/// The SGR a picture sends on nearly every cell: the pen's attributes stay and one or both colours
/// change to truecolour. Written into one reserved span (`CSI 38;2;r;g;b;48;2;r;g;b m`, 36 bytes
/// at most), the same bytes as the delta form. False, writing nothing, when the change is not that.
#[inline]
pub(crate) fn td_sgr_rgb(e: &mut Encoder, attr: u64, b: u64, out: &mut Bytes) -> bool {
if e.depth != ColorDepth::Truecolor {
return false;
}
let fg: u32 = unpack_fg_raw(b);
let bg: u32 = unpack_bg_raw(b);
let fg_new: bool = fg != unpack_fg_raw(e.pen_b);
let bg_new: bool = bg != unpack_bg_raw(e.pen_b);
if !e.pen_known || attr != e.pen_attr || (fg_new && (fg >> 24) != COLOR_TAG_RGB) || (bg_new && (bg >> 24) != COLOR_TAG_RGB) {
false
} else {
let fs: u64 = if e.pal_on && fg_new {
palette_slot(e, fg & 0xffffff)
} else {
0
};
let bs: u64 = if e.pal_on && bg_new {
palette_slot(e, bg & 0xffffff)
} else {
0
};
let mut tmp: [u8; 36] = [0u8; 36];
tmp[0] = 27;
tmp[1] = 91;
let p: u64 = if fg_new {
td_pen_color_at(&mut tmp, 2, false, 30, fg, fs)
} else {
2
};
let q: u64 = if bg_new {
td_pen_color_at(&mut tmp, p, fg_new, 40, bg, bs)
} else {
p
};
tmp[q as usize] = 109;
let n: u64 = q + 1;
rt::push_bytes(out, &tmp[..n as usize]);
e.pen_b = b;
e.stats.sgr = e.stats.sgr + 1;
e.stats.sgr_bytes = e.stats.sgr_bytes + n;
true
}
}

/// The reset form can be shorter than the delta only when the delta turns an attribute off or sets
/// a colour back to the default: otherwise the reset writes `0;`, every parameter the delta
/// writes, and more.
pub(crate) fn td_reset_may_win(e: &Encoder, attr: u64, b: u64) -> bool {
let wb: u64 = tenc_wire_b(e, b);
let pen_b: u64 = tenc_wire_b(e, e.pen_b);
let fg: u32 = unpack_fg_raw(wb);
let bg: u32 = unpack_bg_raw(wb);
(e.pen_attr & !attr) != 0 || (fg == 0 && fg != unpack_fg_raw(pen_b)) || (bg == 0 && bg != unpack_bg_raw(pen_b))
}

/// Brings the pen to cell `(a, b)` with one merged `CSI ..m`: the reset form when the pen is
/// unknown, else the shorter of the delta and the reset form (the delta on a tie), the reset
/// written only when it can be shorter (`td_reset_may_win`).
pub fn write_sgr(e: &mut Encoder, a: u64, b: u64, out: &mut Bytes) {
let attr: u64 = (a >> ATTR_SHIFT) & ATTR_SGR;
let wb: u64 = tenc_wire_b(e, b);
let pen_b: u64 = { let item_5__ = e.pen_b; tenc_wire_b(e, item_5__) };
if (!e.pen_known || attr != e.pen_attr || wb != pen_b) && !td_sgr_rgb(e, attr, wb, out) {
let from: u64 = out.len() as u64;
td_csi(out);
let start: u64 = out.len() as u64;
let reset: bool = if e.pen_known && !td_reset_may_win(e, attr, wb) {
td_sgr_delta(out, e, attr, wb);
false
} else if e.pen_known {
td_sgr_delta(out, e, attr, wb);
let delta_end: u64 = out.len() as u64;
td_sgr_reset(out, e, attr, wb);
let reset_len: u64 = out.len() as u64 - delta_end;
if reset_len < delta_end - start {
copy_within(out, start, delta_end, reset_len);
out.truncate((start + reset_len) as usize);
true
} else {
out.truncate(delta_end as usize);
false
}
} else {
td_sgr_reset(out, e, attr, wb);
true
};
rt::push_byte(out, 109);
e.pen_known = true;
e.pen_attr = attr;
e.pen_b = wb;
e.stats.sgr = e.stats.sgr + 1;
if reset {
e.stats.sgr_resets = e.stats.sgr_resets + 1;
}
e.stats.sgr_bytes = e.stats.sgr_bytes + (out.len() as u64 - from);
}
}

/// UTF-8 bytes of inline glyph `gl` (not pooled).
pub(crate) fn td_glyph_len(gl: u32) -> u64 {
if gl < 0x80 {
1
} else if gl < 0x800 {
2
} else if gl < 0x10000 {
3
} else {
4
}
}

/// `a` is an unlinked width-1 space without underline, reverse, strike or undercurl (`0x1a8`): it
/// looks the same in any foreground and with bold, dim or italic, so only its background has to
/// match the pen. Linked spaces stay un-erased and keep their link across `EL`/`ECH`/`REP`.
pub(crate) fn plain_blank(a: u64) -> bool {
(a & GLYPH_MASK) == 32 && ((a >> WIDTH_SHIFT) & WIDTH_MASK) == 1 && ((a >> ATTR_SHIFT) & BLANK_ATTR_MASK) == 0 && cell_link(a) == 0
}

/// The pen the terminal holds draws a plain blank of background word `b` as is.
pub(crate) fn td_pen_draws_blank(e: &Encoder, b: u64) -> bool {
e.pen_known && (e.pen_attr & BLANK_ATTR_MASK) == 0 && unpack_bg_raw(tenc_wire_b(e, e.pen_b)) == unpack_bg_raw(tenc_wire_b(e, b))
}

/// Where the row's tail of plain blanks on one background starts (`cols` when the last cell is
/// not one), so EL (`CSI K`, which fills with the pen's background) can erase it.
pub(crate) fn tenc_blank_tail_mono(mono: bool, na: &[u64], nb: &[u64], cols: u64) -> u64 {
if cols == 0 {
0
} else {
let bg: u32 = unpack_bg_raw(tenc_wire_b_mono(mono, nb[(cols - 1) as usize]));
{
let mut i: u64 = cols;
loop {
if i == 0 {
break 0;
} else if plain_blank(na[(i - 1) as usize]) && unpack_bg_raw(tenc_wire_b_mono(mono, nb[(i - 1) as usize])) == bg {
{
i = i - 1;
continue;
};
} else {
break i;
}
}
}
}
}

pub(crate) fn tenc_blank_tail(e: &Encoder, na: &[u64], nb: &[u64], cols: u64) -> u64 {
tenc_blank_tail_mono(e.depth == ColorDepth::Mono, na, nb, cols)
}

/// The cells `td_encode_row` wrote itself, and their glyph bytes, counted once when the row ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TdDrawn {
pub(crate) cells: u64,
pub(crate) bytes: u64,
}

/// A changed cell and the row it is in: the cell's column and lanes, the row's `front` and `next`
/// lanes, and where the row's blank tail starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TdCell {
pub(crate) row: u64,
pub(crate) d: u64,
pub(crate) a: u64,
pub(crate) b: u64,
pub(crate) tail: u64,
}

/// Cells `i` and the run's first cell `(a, b)` look the same: both plain blanks on one
/// background, or the same lanes.
pub(crate) fn tenc_same_mono(mono: bool, blank: bool, a: u64, b: u64, ia: u64, ib: u64) -> bool {
let eb: u64 = tenc_wire_b_mono(mono, ib);
if blank {
plain_blank(ia) && unpack_bg_raw(eb) == unpack_bg_raw(b)
} else {
ia == a && eb == b
}
}

/// Length of the run of cells that look like cell `d`, starting at `d` and ending on a changed
/// cell, so nothing past the last change is rewritten.
pub(crate) fn td_run(mono: bool, c: TdCell, blank: bool, fa: &[u64], na: &[u64], fb: &[u64], nb: &[u64], cols: u64) -> u64 {
{
let (mut i, mut n): (u64, u64) = (c.d + 1, 1);
loop {
if i >= cols || !tenc_same_mono(mono, blank, c.a, c.b, na[i as usize], nb[i as usize]) {
break n;
}
{
(i, n) = (i + 1, if ((fa[i as usize] ^ na[i as usize]) | (fb[i as usize] ^ nb[i as usize])) != 0 {
i + 1 - c.d
} else {
n
});
continue;
};
}
}
}

/// Bytes the cursor needs from column `at` to the row's next changed cell at or after `from`:
/// none when it is there or the row has no more changes, else the cheaper of CUF and one byte a
/// cell (what printing through costs at best).
pub(crate) fn td_hop(at: u64, from: u64, fa: &[u64], na: &[u64], fb: &[u64], nb: &[u64], cols: u64) -> u64 {
let nx: u64 = {
let mut i: u64 = from;
loop {
if i >= cols || ((fa[i as usize] ^ na[i as usize]) | (fb[i as usize] ^ nb[i as usize])) != 0 {
break i;
}
{
i = i + 1;
continue;
};
}
};
if nx >= cols || nx == at {
0
} else {
(nx - at).min(csi_n_cost(nx - at))
}
}

/// Writes the changed cell `c` and returns the column after what it wrote: the cell alone; a run
/// of identical cells as the cell and REP, or as ECH when they are blank, when that is fewer
/// bytes than printing them, counting how far each leaves the cursor from the row's next change;
/// or the rest of the row with EL when `c` starts a blank tail longer than EL's 3 bytes. An erase
/// leaves the cursor where it is. A run is measured only when the cell could be erased or
/// repeated, so text costs no look-ahead.
///
/// At `if gl < 0x80 {`: Keep the single-byte case inline; the general writer also handles
/// multi-byte scalars and pooled clusters and is too large to inline.
pub(crate) fn td_cell(g: &Grid, e: &mut Encoder, c: TdCell, fa: &[u64], na: &[u64], fb: &[u64], nb: &[u64], out: &mut Bytes) -> u64 {
let cols: u64 = g.cols;
let d: u64 = c.d;
td_move(g, e, d, c.row, out);
let blank: bool = plain_blank(c.a);
if !(blank && td_pen_draws_blank(e, c.b)) {
write_sgr(e, c.a, c.b, out);
}
let erasable: bool = blank && (e.bce || unpack_bg_raw(c.b) == 0);
let gl: u32 = unpack_glyph(c.a);
let w: u64 = unpack_width(c.a) as u64;
if erasable && d >= c.tail && cols - d > 3 {
if e.osc8 {
td_link(g, e, 0, out);
}
td_csi(out);
rt::push_byte(out, 75);
e.stats.erase_el = e.stats.erase_el + 1;
e.stats.erase_cells = e.stats.erase_cells + (cols - d);
e.stats.erase_bytes = e.stats.erase_bytes + 3;
cols
} else {
let n: u64 = if (erasable || e.rep) && w == 1 && gl < 0x7f && gl >= 0x20 {
td_run(e.depth == ColorDepth::Mono, c, blank, fa, na, fb, nb, cols)
} else {
1
};
let after: u64 = if n >= 4 {
td_hop(d + n, d + n, fa, na, fb, nb, cols)
} else {
0
};
let print: u64 = n + after;
let ech: u64 = if n >= 4 && erasable {
csi_n_cost(n) + td_hop(d, d + n, fa, na, fb, nb, cols)
} else {
print
};
let rep: u64 = if n >= 4 && e.rep {
1 + csi_n_cost(n - 1) + after
} else {
print
};
if ech < print && ech <= rep {
if e.osc8 {
td_link(g, e, 0, out);
}
let erase_from: u64 = out.len() as u64;
td_csi_n(out, n, b'X');
e.stats.erase_ech = e.stats.erase_ech + 1;
e.stats.erase_cells = e.stats.erase_cells + n;
e.stats.erase_bytes = e.stats.erase_bytes + (out.len() as u64 - erase_from);
d + n
} else {
if e.osc8 {
td_link(g, e, cell_link(c.a), out);
}
let glyph_from: u64 = out.len() as u64;
if gl < 0x80 {
rt::push_byte(out, gl as u8);
} else {
write_cell_utf8(g, c.a, out);
}
e.stats.cells = e.stats.cells + 1;
e.stats.cell_bytes = e.stats.cell_bytes + (out.len() as u64 - glyph_from);
let end: u64 = if rep < print {
let at: u64 = out.len() as u64;
td_csi_n(out, n - 1, b'b');
e.stats.rep = e.stats.rep + 1;
e.stats.rep_cells = e.stats.rep_cells + (n - 1);
e.stats.rep_bytes = e.stats.rep_bytes + (out.len() as u64 - at);
d + n
} else {
d + w
};
e.col = end;
e.pos_known = end < cols && !is_pooled_glyph(gl) && !(e.explicit_cursor_pos && gl >= 0x80);
end
}
}
}

/// Opens the link in slot `slot` of `g.links` (OSC 8), or closes the open one for slot 0, when
/// it differs from the link the terminal has open. `Grid.links` is sanitized by `link_slot`, so
/// no ESC/BEL/C1 byte in a caller's URL can close this opener or inject another sequence.
pub(crate) fn td_link(g: &Grid, e: &mut Encoder, slot: u64, out: &mut Bytes) {
let eff: u64 = if slot != 0 && slot <= g.links.len() as u64 {
slot
} else {
0
};
if eff != e.pen_link {
let from: u64 = out.len() as u64;
rt::push_bytes(out, "\u{1b}]8;;".as_bytes());
if eff != 0 {
rt::push_bytes(out, g.links[(eff - 1) as usize].as_bytes());
}
rt::push_bytes(out, "\u{1b}\\".as_bytes());
e.pen_link = eff;
e.stats.links = e.stats.links + 1;
e.stats.link_bytes = e.stats.link_bytes + (out.len() as u64 - from);
}
}

/// Encodes the changed cells of `row`: move, SGR delta, then the glyph, a run or an erase.
/// Continuation cells are written by their wide head. After the last column or a pooled cluster
/// (whose width terminals disagree on) the cursor position counts as unknown, so the next move is
/// a CUP. A blank keeps the pen's foreground.
///
/// At `let fa: [u64] = slice_u64(g.front_a, base, base + cols);`: Borrow and validate each row
/// once, rather than again for every changed cell.
///
/// At `let text: bool = e.pos_known && e.col == d && e.row == row && e.pen_known…`: Most changed
/// cells are text under the cursor in the pen's style: one byte and nothing to decide (unless
/// REP could repeat it), so they are written here and counted when the row ends.
///
/// At `let glyph: bool = gl >= 0x80 && gl < 0x110000…`: A picture's cells are mostly one
/// non-ASCII glyph (an octant, braille or block) in two colours of their own: no run can repeat
/// or erase them, so they take the move, the SGR and the glyph here, without `td_cell`'s choices.
pub(crate) fn td_encode_row(g: &Grid, e: &mut Encoder, row: u64, out: &mut Bytes) {
let cols: u64 = g.cols;
let base: u64 = row * cols;
{
let fa = slice_u64(&g.front_a, base, base + cols);
let na = slice_u64(&g.next_a, base, base + cols);
let fb = slice_u64(&g.front_b, base, base + cols);
let nb = slice_u64(&g.next_b, base, base + cols);
if cols <= fa.len() as u64 && cols <= na.len() as u64 && cols <= fb.len() as u64 && cols <= nb.len() as u64 {
let tail: u64 = tenc_blank_tail(e, na, nb, cols);
let mono: bool = e.depth == ColorDepth::Mono;
let drawn: TdDrawn = {
let (mut c, mut n, mut gb): (u64, u64, u64) = (0, 0, 0);
loop {
let d: u64 = 'find_10: { for i in c..cols {
if ((fa[i as usize] ^ na[i as usize]) | (fb[i as usize] ^ nb[i as usize])) != 0 {
break 'find_10 i;
}
}
cols
 };
if d >= cols {
break TdDrawn { cells: n, bytes: gb };
}
let a: u64 = na[d as usize];
let b: u64 = tenc_wire_b_mono(mono, nb[d as usize]);
let eb: u64 = tenc_wire_b_mono(mono, e.pen_b);
let gl: u64 = a & GLYPH_MASK;
let space_ok: bool = gl != 0x20 || (d < tail && (d + 1 >= cols || (na[(d + 1) as usize] & GLYPH_MASK) != 0x20));
let text: bool = e.pos_known && e.col == d && e.row == row && e.pen_known && gl >= 0x20 && gl < 0x7f && space_ok && ((a >> ATTR_SHIFT) & ATTR_SGR) == e.pen_attr && b == eb && ((a >> WIDTH_SHIFT) & WIDTH_MASK) == 1 && (!e.osc8 || cell_link(a) == e.pen_link) && !(e.rep && d + 1 < cols && na[(d + 1) as usize] == a && tenc_wire_b_mono(mono, nb[(d + 1) as usize]) == b);
let glyph: bool = gl >= 0xa0 && gl < 0x110000 && (gl < 0xd800 || gl > 0xdfff) && ((a >> WIDTH_SHIFT) & WIDTH_MASK) == 1 && !e.osc8;
if text {
let pen_b: u64 = tenc_wire_b_mono(mono, e.pen_b);
let osc8: bool = e.osc8;
let rep: bool = e.rep;
let want_mask: u64 = (ATTR_SGR << ATTR_SHIFT) | (WIDTH_MASK << WIDTH_SHIFT) | (if osc8 {
LINK_MASK << FLAGS_SHIFT
} else {
0
});
let want_bits: u64 = (e.pen_attr << ATTR_SHIFT) | (1u64 << WIDTH_SHIFT) | (if osc8 {
e.pen_link << FLAGS_SHIFT
} else {
0
});
let run_end: u64 = {
let mut j: u64 = d + 1;
loop {
if j >= cols {
break j;
}
let ja: u64 = na[j as usize];
let jb: u64 = nb[j as usize];
if ((fa[j as usize] ^ ja) | (fb[j as usize] ^ jb)) == 0 {
break j;
}
let jgl: u64 = ja & GLYPH_MASK;
if jgl >= 0x20 && jgl < 0x7f && (jgl != 0x20 || (j < tail && (j + 1 >= cols || (na[(j + 1) as usize] & GLYPH_MASK) != 0x20))) && (ja & want_mask) == want_bits && tenc_wire_b_mono(mono, jb) == pen_b && !(rep && j + 1 < cols && na[(j + 1) as usize] == ja && tenc_wire_b_mono(mono, nb[(j + 1) as usize]) == tenc_wire_b_mono(mono, jb)) {
{
j = j + 1;
continue;
};
} else {
break j;
}
}
};
let count: u64 = run_end - d;
let p0: u64 = out.len() as u64;
out.resize((p0 + count) as usize, 0);
{
let dst = &mut out[p0 as usize..(p0 + count) as usize];
if count <= dst.len() as u64 {
for k in 0..count {
dst[k as usize] = (na[(d + k) as usize] & 0x7f) as u8;
}
}
}
e.col = run_end;
if run_end >= cols {
e.pos_known = false;
}
{
(c, n, gb) = (run_end, n + count, gb + count);
continue;
};
} else if glyph {
if !(e.pos_known && e.col == d && e.row == row) {
td_move(g, e, d, row, out);
}
if !e.pen_known || ((a >> ATTR_SHIFT) & ATTR_SGR) != e.pen_attr || b != eb {
write_sgr(e, a, b, out);
}
let len: u64 = rt::bytes::bytes_::push_scalar(out, gl as u32);
e.col = d + 1;
e.pos_known = d + 1 < cols && !e.explicit_cursor_pos;
{
(c, n, gb) = (d + 1, n + 1, gb + len);
continue;
};
} else if unpack_width(a) == 0 {
{
c = d + 1;
continue;
};
} else {
{
c = td_cell(g, e, TdCell { row, d, a, b, tail }, fa, na, fb, nb, out);
continue;
};
}
}
};
e.stats.cells = e.stats.cells + drawn.cells;
e.stats.cell_bytes = e.stats.cell_bytes + drawn.bytes;
}
}
}

/// Encodes every damaged row that differs, in row order. `settle_damage` has left only rows
/// that differ, and a scroll (`scrolled`) the rows it moved, which may now be right: then
/// `row_differs` drops those with one vectorized read, which the cell loop below is not.
pub(crate) fn td_encode_rows(g: &Grid, e: &mut Encoder, out: &mut Bytes, scrolled: bool) {
let words: u64 = g.row_damage.len() as u64;
for w_idx in 0..words {
let w: u64 = g.row_damage[w_idx as usize];
if w != 0 {
let base_row: u64 = w_idx * 64;
{
let mut rem: u64 = w;
loop {
if rem == 0 {
break;
}
let bit: u64 = rem.trailing_zeros() as u64;
let r: u64 = base_row + bit;
if r < g.rows && (!scrolled || row_differs(g, r)) {
td_encode_row(g, e, r, out);
}
{
rem = rem & (rem - 1);
continue;
};
}
}
}
}
}

/// Places and shows the cursor when the grid wants it visible, else hides it.
pub(crate) fn td_finish_cursor(g: &Grid, e: &mut Encoder, out: &mut Bytes) {
if g.cursor_visible && g.cursor_col < g.cols && g.cursor_row < g.rows {
td_move(g, e, g.cursor_col, g.cursor_row, out);
let from: u64 = out.len() as u64;
if !e.cursor_known || !e.cursor_shown {
write_private_mode(out, 25, true);
}
e.stats.cursor_bytes = e.stats.cursor_bytes + (out.len() as u64 - from);
e.cursor_shown = true;
} else {
if e.inline {
td_move(g, e, 0, 0, out);
}
let from: u64 = out.len() as u64;
if !e.cursor_known || e.cursor_shown {
write_private_mode(out, 25, false);
}
e.stats.cursor_bytes = e.stats.cursor_bytes + (out.len() as u64 - from);
e.cursor_shown = false;
}
e.cursor_known = true;
}

/// Appends the bytes that bring the terminal from `front` to `next` (plus the cursor), then
/// commits `next` into `front`. A frame that scrolls or writes a cell is bracketed in DEC mode
/// 2026 when `e.sync`; one that only moves, shows or hides the cursor is not, and one that changes
/// nothing appends nothing. Returns the number of bytes appended.
///
/// At `let changed: u64 = settle_damage(mut g);`: Rows cleared and painted again the same are
/// dropped here, once, so a frame that repaints everything and changes nothing reads each row
/// once and does nothing more.
pub fn diff(g: &mut Grid, e: &mut Encoder, out: &mut Bytes) -> u64 {
let start: u64 = out.len() as u64;
let erased: bool = e.area > 0;
if e.pal_dirty || e.depth_dirty || erased {
invalidate(g);
e.pen_known = false;
e.pal_dirty = false;
e.depth_dirty = false;
}
let changed: u64 = settle_damage(g);
if e.sync && (changed > 0 || erased) {
write_private_mode(out, MODE_SYNC, true);
}
let body: u64 = out.len() as u64;
if erased {
td_area(e, out);
}
let scrolls: u64 = e.stats.scrolls;
let hashed: bool = if erased {
false
} else {
scroll_if_cheaper(g, e, out, changed)
};
{ let scrolled = e.stats.scrolls != scrolls; td_encode_rows(g, e, out, scrolled) };
td_link(g, e, 0, out);
let drew: bool = out.len() as u64 != body;
if !drew {
out.truncate(start as usize);
}
td_finish_cursor(g, e, out);
if drew && e.sync {
write_private_mode(out, MODE_SYNC, false);
e.stats.sync_bytes = e.stats.sync_bytes + (body - start) + 8;
}
if hashed {
commit_hashed(g);
} else if e.hard_scroll {
commit(g);
} else {
commit_unhashed(g);
}
tg_maybe_amortized_compact(g);
e.has_frame = true;
let n: u64 = out.len() as u64 - start;
e.stats.frames = e.stats.frames + 1;
if n == 0 {
e.stats.frames_skipped = e.stats.frames_skipped + 1;
}
e.stats.bytes = e.stats.bytes + n;
n
}

// --- Cursor-move search ---
// The cursor-move search (ultraviolet's `moveCursor`, with neovim's short-repeat thresholds).
// From a known place, every way of reaching the target is priced in bytes and the cheapest is
// written:
// - CUP `CSI r;c H`, the only choice when the place is unknown, and never one in inline mode,
//   whose rows are not the screen's: there CR finds the column on the row the cursor is known to be;
// - a row change by LF repeated (down, while that is shorter than CUD) or by CUU / CUD, or by
//   VPA `CSI n d` to a row whose number is shorter than the distance (never inline, whose rows
//   are not the screen's), then across the target row by nothing, CUF, CUB, BS repeated (while
//   shorter than CUB), CR, CR then CUF, CHA `CSI n G` to a column whose number is shorter than
//   the distance, or by printing the cells in between as they already are, from where the
//   cursor stands or from the left edge after a CR.
// Printing through has no length cap: its real bytes are compared, and the scan stops as soon
// as they exceed the best escape, so a move reads at most a few cells. A tie goes to the later
// entry of this list. Nothing is allocated.
/// Bytes of a counted CSI such as CUF `CSI n C` (also CUB, CUU, CUD, CHA, VPA, ECH and REP);
/// `n == 1` omits the number.
pub(crate) fn csi_n_cost(n: u64) -> u64 {
if n == 1 {
3
} else {
3 + rt::text::decimal_len(n)
}
}

/// Bytes of CUP to 0-based `(col, row)`: `CSI H`, `CSI r H` at column 0, else `CSI r;c H`.
pub(crate) fn cup_cost(col: u64, row: u64) -> u64 {
if col == 0 && row == 0 {
3
} else if col == 0 {
3 + rt::text::decimal_len(row + 1)
} else {
4 + rt::text::decimal_len(row + 1) + rt::text::decimal_len(col + 1)
}
}

/// Appends `CSI n <fin>`, the number omitted when it is 1.
pub(crate) fn td_csi_n(out: &mut Bytes, n: u64, fin: u8) {
td_csi(out);
if n != 1 {
td_decimal(out, n);
}
rt::push_byte(out, fin);
}

pub(crate) fn td_cup(out: &mut Bytes, col: u64, row: u64) {
td_csi(out);
if col != 0 || row != 0 {
td_decimal(out, row + 1);
if col != 0 {
rt::push_byte(out, 59);
td_decimal(out, col + 1);
}
}
rt::push_byte(out, 72);
}

/// How the cursor crosses the target row once it is on it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TmAcross {
Stay,
Forward,
Through,
Back,
Backspace,
Home,
HomeForward,
HomeThrough,
Column,
}

/// The pen the terminal holds draws cell `(a, b)` as it is: the same attributes and colors, or a
/// plain blank on the pen's background.
pub(crate) fn td_pen_draws(e: &Encoder, a: u64, b: u64) -> bool {
let link: bool = !e.osc8 || cell_link(a) == e.pen_link;
link && (if plain_blank(a) {
td_pen_draws_blank(e, b)
} else {
((a >> ATTR_SHIFT) & ATTR_SGR) == e.pen_attr && tenc_wire_b(e, b) == tenc_wire_b(e, e.pen_b)
})
}

/// Bytes to print the cells `from..to` of the row at `base` as `next` holds them, when the pen
/// draws each one as it is and they come to at most `room` bytes. A continuation, a pooled
/// cluster (whose width terminals disagree on) or a glyph crossing `to` cannot be printed through.
/// A cell printed takes at least a byte a column (a wide glyph is 3 or 4 bytes for 2), so a span
/// wider than `room` is not read.
pub(crate) fn td_through_cost(g: &Grid, e: &Encoder, base: u64, from: u64, to: u64, room: u64) -> Option<u64> {
if !e.pen_known || to < from || to - from > room {
None
} else {
{
let (mut i, mut cost): (u64, u64) = (from, 0);
loop {
if i >= to {
break if i == to {
Some(cost)
} else {
None
};
}
let a: u64 = g.next_a[(base + i) as usize];
let w: u64 = unpack_width(a) as u64;
let gl: u32 = unpack_glyph(a);
let bytes: u64 = cost + td_glyph_len(gl);
if w == 0 || is_pooled_glyph(gl) || (e.explicit_cursor_pos && gl >= 0x80) || bytes > room || !td_pen_draws(e, a, g.next_b[(base + i) as usize]) {
break None;
}
{
(i, cost) = (i + w, bytes);
continue;
};
}
}
}
}

/// Prints the cells `from..to` of the row at `base`; `td_through_cost` said they can be.
pub(crate) fn td_print_through(g: &Grid, e: &mut Encoder, base: u64, from: u64, to: u64, out: &mut Bytes) {
for i in from..to {
write_cell_utf8(g, g.next_a[(base + i) as usize], out);
}
e.stats.move_through = e.stats.move_through + 1;
e.stats.through_cells = e.stats.through_cells + (to - from);
}

/// Moves the cursor from its known place to another one, `(col, row)`.
pub(crate) fn td_move_known(g: &Grid, e: &mut Encoder, col: u64, row: u64, out: &mut Bytes) {
let from: u64 = e.col;
let up: bool = row < e.row;
let dy: u64 = if up {
e.row - row
} else {
row - e.row
};
let lf: bool = e.lf && !up && dy > 0 && dy < csi_n_cost(dy);
let vert_rel: u64 = if dy == 0 {
0
} else if lf {
dy
} else {
csi_n_cost(dy)
};
let vpa: bool = !e.inline && dy > 0 && csi_n_cost(row + 1) < vert_rel;
let vert: u64 = if vpa {
csi_n_cost(row + 1)
} else {
vert_rel
};
let cup: u64 = if e.inline {
1u64 << 32
} else {
cup_cost(col, row)
};
let base: u64 = row * g.cols;
let mut found: bool = false;
let mut limit: u64 = if vert > cup {
0
} else {
cup - vert
};
let mut across: TmAcross = TmAcross::Stay;
if vert <= cup {
if col == 0 {
if limit >= 1 {
found = true;
limit = 1;
across = TmAcross::Home;
}
} else if limit >= 2 {
if 1 + csi_n_cost(col) <= limit {
found = true;
limit = 1 + csi_n_cost(col);
across = TmAcross::HomeForward;
}
if let Some(value) = td_through_cost(g, e, base, 0, col, limit - 1) {
found = true;
limit = 1 + value;
across = TmAcross::HomeThrough;
}
}
if csi_n_cost(col + 1) <= limit {
found = true;
limit = csi_n_cost(col + 1);
across = TmAcross::Column;
}
if from > col {
let n: u64 = from - col;
if n < csi_n_cost(n) && n <= limit {
found = true;
limit = n;
across = TmAcross::Backspace;
} else if csi_n_cost(n) <= limit {
found = true;
limit = csi_n_cost(n);
across = TmAcross::Back;
}
} else if from < col {
let n: u64 = col - from;
if csi_n_cost(n) <= limit {
found = true;
limit = csi_n_cost(n);
across = TmAcross::Forward;
}
if let Some(value) = td_through_cost(g, e, base, from, col, limit) {
found = true;
limit = value;
across = TmAcross::Through;
}
} else {
found = true;
across = TmAcross::Stay;
}
}
if !found {
td_cup(out, col, row);
e.stats.move_cup = e.stats.move_cup + 1;
} else {
if vpa {
td_csi_n(out, row + 1, b'd');
} else if lf {
if dy > 0 {
out.resize((out.len() as u64 + dy) as usize, 10);
}
e.stats.move_lf = e.stats.move_lf + dy;
} else if dy > 0 && up {
td_csi_n(out, dy, b'A');
e.stats.move_cuu = e.stats.move_cuu + 1;
} else if dy > 0 {
td_csi_n(out, dy, b'B');
e.stats.move_cud = e.stats.move_cud + 1;
}
match across {
TmAcross::Stay => {},
TmAcross::Forward => {
td_csi_n(out, col - from, b'C');
e.stats.move_cuf = e.stats.move_cuf + 1;
},
TmAcross::Through => td_print_through(g, e, base, from, col, out),
TmAcross::Back => {
td_csi_n(out, from - col, b'D');
e.stats.move_cub = e.stats.move_cub + 1;
},
TmAcross::Backspace => {
if from > col {
out.resize((out.len() as u64 + (from - col)) as usize, 8);
}
e.stats.move_bs = e.stats.move_bs + (from - col);
},
TmAcross::Home => {
rt::push_byte(out, 13);
e.stats.move_cr = e.stats.move_cr + 1;
},
TmAcross::HomeForward => {
rt::push_byte(out, 13);
td_csi_n(out, col, b'C');
e.stats.move_cr = e.stats.move_cr + 1;
e.stats.move_cuf = e.stats.move_cuf + 1;
},
TmAcross::HomeThrough => {
rt::push_byte(out, 13);
e.stats.move_cr = e.stats.move_cr + 1;
td_print_through(g, e, base, 0, col, out);
},
TmAcross::Column => {
td_csi_n(out, col + 1, b'G');
},
}
}
}

/// Moves the terminal cursor to `(col, row)` by the fewest bytes: none when it is already there,
/// CUP when its place is unknown, else the cheapest of the candidates above. Inline, an unknown
/// place is only an unknown column (the cursor waits past the last one, or a cluster's width is in
/// doubt) on the row it is known to be on, so a CR makes it known.
pub(crate) fn td_move(g: &Grid, e: &mut Encoder, col: u64, row: u64, out: &mut Bytes) {
let start: u64 = out.len() as u64;
if !e.pos_known && e.inline {
rt::push_byte(out, 13);
e.stats.move_cr = e.stats.move_cr + 1;
e.col = 0;
e.pos_known = true;
}
if !e.pos_known {
td_cup(out, col, row);
e.stats.move_cup = e.stats.move_cup + 1;
} else if e.row != row || e.col != col {
td_move_known(g, e, col, row, out);
}
e.stats.move_bytes = e.stats.move_bytes + (out.len() as u64 - start);
e.pos_known = true;
e.col = col;
e.row = row;
}

// --- Encoder byte accounting ---
// Where the encoder's bytes went, by mechanism (notcurses' `ncstats`): every byte `diff` appends
// is counted in exactly one `*_bytes` field, so a byte budget that fails names the mechanism
// that grew. The counts are plain adds at the sites that write an escape; nothing is allocated,
// formatted or branched on, and the encoder never reads them. They run from the encoder's first
// frame; a caller that wants one frame's numbers sets `e.stats = EncoderStats {}` before it.
#[derive(Clone, Copy, Debug)]
pub struct EncoderStats {
/// Calls to `diff`, and those that wrote nothing.
pub frames: u64,
pub frames_skipped: u64,
/// Every byte appended; the sum of the `*_bytes` fields below.
pub bytes: u64,
/// Changed cells drawn by printing their glyph.
pub cells: u64,
pub cell_bytes: u64,
/// Cursor moves by kind. `move_lf` and `move_bs` count bytes (one per row or column);
/// `move_through` counts moves made by printing the unchanged cells in between, and
/// `through_cells` those cells.
pub move_cup: u64,
pub move_cuf: u64,
pub move_cub: u64,
pub move_cuu: u64,
pub move_cud: u64,
pub move_cr: u64,
pub move_lf: u64,
pub move_bs: u64,
pub move_through: u64,
pub through_cells: u64,
pub move_bytes: u64,
/// SGR sequences written, and how many of them took the reset form.
pub sgr: u64,
pub sgr_resets: u64,
pub sgr_bytes: u64,
/// Erases: EL to the end of a row and ECH over a run, with the cells they covered.
pub erase_el: u64,
pub erase_ech: u64,
pub erase_cells: u64,
pub erase_bytes: u64,
/// REP sequences, the cells they repeated and their bytes (the repeated glyph itself is a cell).
pub rep: u64,
pub rep_cells: u64,
pub rep_bytes: u64,
/// Hardware scrolls, the lines they moved and their bytes (margins, SU or SD, margin reset).
pub scrolls: u64,
pub scroll_lines: u64,
pub scroll_bytes: u64,
/// Frames whose rows were searched for a scroll: the rest were ruled out by their hashes.
pub scroll_searches: u64,
/// OSC 8 links opened or closed, and their bytes.
pub links: u64,
pub link_bytes: u64,
/// The mode 2026 bracket, and cursor show or hide.
pub sync_bytes: u64,
pub cursor_bytes: u64,
}

/// The bytes the mechanisms account for; equal to `s.bytes` after any number of frames.
pub fn stats_accounted(s: EncoderStats) -> u64 {
s.cell_bytes + s.move_bytes + s.sgr_bytes + s.erase_bytes + s.rep_bytes + s.scroll_bytes + s.sync_bytes + s.cursor_bytes + s.link_bytes
}
