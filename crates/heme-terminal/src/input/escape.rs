//! `pkg/terminal/input/escape.blood`.
use crate::*;

/// A parsed CSI sequence: private `marker` (`<`, `=`, `>`, `?` or 0), last `inter`mediate byte,
/// `fin`al byte, the first five parameters (0 when absent), `sub1`, the first sub-parameter of
/// parameter 1 (Kitty's event kind), `shifted` and `base`, the second and third sub-parameters of
/// parameter 0 (Kitty's alternate keys; 0 when absent), and `end`, the index after the final byte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TiCsi {
pub(crate) marker: u8,
pub(crate) inter: u8,
pub(crate) fin: u8,
pub(crate) extra_nonzero: bool,
pub(crate) p0: u64,
pub(crate) p1: u64,
pub(crate) p2: u64,
pub(crate) p3: u64,
pub(crate) p4: u64,
pub(crate) sub1: u64,
pub(crate) shifted: u64,
pub(crate) base: u64,
pub(crate) end: u64,
}

/// Parses the CSI whose parameters start at `from`. `fin` is 0 when the input ends first, 1
/// when a non-CSI byte interrupts the sequence, and 2 when the sequence exceeds `TI_CSI_MAX`
/// (the caller drains the remaining parameter/intermediate bytes through the final byte).
/// For SGR mouse (`marker == '<'`), leading `'-'` on coordinate fields 1 and 2 clamps to 0.
pub(crate) fn ti_parse_csi(input: &[u8], from: u64) -> TiCsi {
let first: u8 = if from < input.len() as u64 {
input[from as usize]
} else {
0
};
let marker: u8 = if first >= 0x3c && first <= 0x3f {
first
} else {
0
};
let start: u64 = if marker != 0 {
from + 1
} else {
from
};
let limit: u64 = from - 2 + TI_CSI_MAX;
let mut c: TiCsi = TiCsi { marker, inter: 0, fin: 0, extra_nonzero: false, p0: 0, p1: 0, p2: 0, p3: 0, p4: 0, sub1: 0, shifted: 0, base: 0, end: input.len() as u64 };
{
let (mut i, mut field, mut sub, mut cur, mut neg, mut has_digit): (u64, u64, u64, u64, bool, bool) = (start, 0, 0, 0, false, false);
loop {
if i >= input.len() as u64 {
break;
} else if i >= limit {
c.fin = 2;
c.end = i;
break;
} else {
let b: u8 = input[i as usize];
if b >= 0x30 && b <= 0x39 {
if c.inter != 0 {
c.inter = 0xff;
{
(i, has_digit) = (i + 1, true);
continue;
};
} else {
let grown: u64 = cur * 10 + (b - 48) as u64;
{
(i, cur, has_digit) = (i + 1, if grown > TI_PARAM_MAX {
TI_PARAM_MAX
} else {
grown
}, true);
continue;
};
}
} else if b == 0x2d && marker == b'<' && c.inter == 0 && (field == 1 || field == 2) && sub == 0 && !neg && !has_digit {
{
(i, cur, neg, has_digit) = (i + 1, 0, true, false);
continue;
};
} else if b == 0x3b || b == 0x3a || (b >= 0x40 && b <= 0x7e) {
if neg && (!has_digit || b == 0x3a) {
c.inter = 0xff;
}
let val: u64 = if neg {
0
} else {
cur
};
if b != 0x3b && b != 0x3a || c.inter == 0 {
if sub == 0 {
if field == 0 {
c.p0 = val;
} else if field == 1 {
c.p1 = val;
} else if field == 2 {
c.p2 = val;
} else if field == 3 {
c.p3 = val;
} else if field == 4 {
c.p4 = val;
} else if val != 0 {
c.extra_nonzero = true;
}
} else if sub == 1 && field == 1 {
c.sub1 = val;
} else if field == 0 && sub == 1 {
c.shifted = val;
} else if field == 0 && sub == 2 {
c.base = val;
} else if val != 0 {
c.extra_nonzero = true;
}
} else {
c.inter = 0xff;
}
if b == 0x3b {
{
(i, field, sub, cur, neg, has_digit) = (i + 1, field + 1, 0, 0, false, false);
continue;
};
} else if b == 0x3a {
{
(i, sub, cur, neg, has_digit) = (i + 1, sub + 1, 0, false, false);
continue;
};
} else {
c.fin = b;
c.end = i + 1;
break;
}
} else if b == 0x24 && marker == 0 && c.inter == 0 && field == 0 && sub == 0 && has_digit && !neg && ti_tilde_key(cur) != 0 {
// rxvt marks Shift+key on single-parameter tilde keys with trailing '$' (e.g. CSI 7 $).
c.p0 = cur;
c.fin = b;
c.end = i + 1;
break;
} else if b >= 0x20 && b <= 0x2f {
c.inter = if c.inter == 0 {
b
} else {
0xff
};
{
i = i + 1;
continue;
};
} else if b >= 0x3c && b <= 0x3f {
c.inter = 0xff;
{
i = i + 1;
continue;
};
} else {
c.fin = 1;
c.end = i;
break;
}
}
}
}
c
}

/// Key for a `CSI n ~` code: Home, Insert, Delete, End, PgUp, PgDn, F1..F12; 0 when unknown.
pub(crate) fn ti_tilde_key(n: u64) -> u32 {
if n == 1 || n == 7 {
KEY_HOME
} else if n == 2 {
KEY_INSERT
} else if n == 3 {
KEY_DELETE
} else if n == 4 || n == 8 {
KEY_END
} else if n == 5 {
KEY_PAGE_UP
} else if n == 6 {
KEY_PAGE_DOWN
} else if n >= 11 && n <= 15 {
KEY_F1 + (n - 11) as u32
} else if n >= 17 && n <= 21 {
KEY_F1 + (n - 12) as u32
} else if n >= 23 && n <= 26 {
KEY_F1 + (n - 13) as u32
} else if n == 28 || n == 29 {
KEY_F1 + (n - 14) as u32
} else if n >= 31 && n <= 34 {
KEY_F1 + (n - 15) as u32
} else {
0
}
}

/// Decodes xterm `modifyOtherKeys` `CSI 27 ; mods ; code ~`, mapping C0/DEL to functional keys.
pub(crate) fn ti_code_key(code: u64, mods: u8, unknown: Event) -> Event {
if code == 27 {
return ti_key(KEY_ESCAPE, mods);
}
if code == 13 {
return ti_key(KEY_ENTER, mods);
}
if code == 9 {
return ti_key(KEY_TAB, mods);
}
if code == 8 || code == 127 {
return ti_key(KEY_BACKSPACE, mods);
}
if code == 0 || !ti_is_scalar(code) || code < 32 || (code >= 0x80 && code <= 0x9f) {
return unknown;
}
ti_typed(code as u32, mods)
}

/// Lowest pressed mouse button bit (0..2) in `held`, or 3 if none are held.
pub(crate) fn ti_lowest_held(held: u8) -> u8 {
if (held & 1) != 0 {
0
} else if (held & 2) != 0 {
1
} else if (held & 4) != 0 {
2
} else {
3
}
}

/// Key for a letter-final CSI or SS3 key (`A`..`D` arrows, `H`/`F` Home/End, `P`..`S` F1..F4,
/// `M` keypad Enter); 0 when unknown.
pub(crate) fn ti_letter_key(f: u8) -> u32 {
if f == b'A' {
KEY_UP
} else if f == b'B' {
KEY_DOWN
} else if f == b'C' {
KEY_RIGHT
} else if f == b'D' {
KEY_LEFT
} else if f == b'H' {
KEY_HOME
} else if f == b'F' {
KEY_END
} else if f >= b'P' && f <= b'S' {
KEY_F1 + (f - 80) as u32
} else if f == b'M' {
KEY_ENTER
} else {
0
}
}

pub(crate) fn ti_kind(sub: u64) -> u8 {
if sub >= 1 && sub <= 3 {
sub as u8
} else {
KEY_PRESS
}
}

impl Event {
/// Whether `ev` is a key that types `c` in the active layout (`q` for quit): a press or repeat
/// typing it, or the release of the key that does (a release types nothing, so its key, without
/// shift, is matched). Any modifiers; check `mods` for a chord.
pub fn types(self, c: u32) -> bool {
if let Event::Key { code, mods: _, kind, key, us_key: _ } = self {
if kind == KEY_RELEASE {
let norm: u32 = ti_keypad(key);
norm == c || (c >= b'A' as u32 && c <= b'Z' as u32 && norm == c + 32)
} else {
code == c
}
} else {
false
}
}
}

impl Event {
/// Whether `ev` is the key at the place `at` has on a US layout, whatever the active layout types
/// there (`w` for forward also on Dvorak, where that key types `,`). `at` is the unshifted key:
/// a small letter, a digit, `;` and so on, or a `KEY_*` code. Where the terminal does not say
/// where keys are (`InputForm.us_keys` false), the key's own unshifted character stands in.
pub fn at_us_key(self, at: u32) -> bool {
if let Event::Key { code: _, mods: _, kind: _, key, us_key } = self {
if let Some(value) = us_key {
value == at
} else {
key == at
}
} else {
false
}
}
}

/// One key binding: by the character a key types (`Event.types`), or by its place on a US layout
/// (`Event.at_us_key`), for keys that move or look, where the layout should not matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyBind {
Types(u32),
AtUsKey(u32),
}
rt::shown_piece!(KeyBind);
impl std::fmt::Display for KeyBind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
KeyBind::Types(v0) => write!(f, "KeyBind.Types {{ c: {} }}", v0),
KeyBind::AtUsKey(v0) => write!(f, "KeyBind.AtUsKey {{ at: {} }}", v0),
}
}
}

impl Event {
/// The index of the binding in `binds` that `ev` takes, `None` for none. Bindings by place come
/// first, and a key one of them takes is never also its character: on Dvorak the key at US `d`
/// types `e`, so where `d` is bound by place it strafes and never counts as `e`.
pub fn binding(self, binds: &Vec<KeyBind>) -> Option<u64> {
let placed: Option<u64> = 'find_2: { for i in 0..binds.len() as u64 {
if let KeyBind::AtUsKey(at) = binds[i as usize] && self.at_us_key(at) {
break 'find_2 Some(i);
}
}
None
 };
if matches!(placed, Some(_)) {
placed
} else {
'find_4: { for i in 0..binds.len() as u64 {
if let KeyBind::Types(c) = binds[i as usize] && self.types(c) {
break 'find_4 Some(i);
}
}
None
 }
}
}
}

/// An SGR 1006 report: button code `cb` (low 2 bits the button, +4 shift, +8 alt, +16 ctrl,
/// +32 motion, +64 wheel, +128 extra buttons, +256 left the window), 1-based `col` and `row`, `M`
/// press, `m` release. In the pixel form `col` and `row` are pixels, made 0-based the same way
/// (xterm counts pixels from 1; kitty from 0, so it lands one pixel up and left), then divided by
/// the cell; with no cell size known the place is cell 0.
pub(crate) fn ti_mouse(cb: u64, col: u64, row: u64, release: bool, form: InputForm, unknown: Event) -> Event {
let low: u64 = cb & 3;
let mods: u8 = (if (cb & 4) != 0 {
MOD_SHIFT
} else {
0
}) | (if (cb & 8) != 0 {
MOD_ALT
} else {
0
}) | (if (cb & 16) != 0 {
MOD_CTRL
} else {
0
});
let extra: bool = (cb & 128) != 0;
let wheel: bool = !extra && (cb & 64) != 0;
let mut button: u8 = (if extra {
low + 4
} else {
low
}) as u8;
let mut kind: u8 = MOUSE_PRESS;
if (cb & 256) != 0 {
kind = MOUSE_LEAVE;
} else if (cb & 32) != 0 {
// Check motion before wheel: URxvt keeps the wheel bit set during subsequent motion reports.
if wheel {
let held: u8 = ti_lowest_held(form.held_buttons);
if held < 3 {
kind = MOUSE_DRAG;
button = held;
} else {
kind = MOUSE_MOVE;
button = 3;
}
} else if !extra && low == 3 {
kind = MOUSE_MOVE;
} else {
kind = MOUSE_DRAG;
}
} else if wheel {
// A wheel release carries no scroll action.
if release {
return unknown;
}
kind = MOUSE_SCROLL_UP + low as u8;
} else if !extra && low == 3 {
// X10 and ConEmu encode release with button 3; resolve to the lowest held button.
let held: u8 = ti_lowest_held(form.held_buttons);
if release && held < 3 {
kind = MOUSE_RELEASE;
button = held;
} else {
return unknown;
}
} else if release {
kind = MOUSE_RELEASE;
} else {
kind = MOUSE_PRESS;
}
let c: u64 = if col > 0 {
col - 1
} else {
0
};
let r: u64 = if row > 0 {
row - 1
} else {
0
};
if !form.pixels {
Event::Mouse { kind, button, col: c as u32, row: r as u32, mods, sub_x: 128, sub_y: 128 }
} else {
let w: u64 = form.w as u64;
let h: u64 = form.h as u64;
Event::Mouse { kind, button, mods, col: if w == 0 {
0
} else {
(c / w) as u32
}, row: if h == 0 {
0
} else {
(r / h) as u32
}, sub_x: if w == 0 {
128
} else {
((c % w) * 256 / w) as u8
}, sub_y: if h == 0 {
128
} else {
((r % h) * 256 / h) as u8
} }
}
}

/// A size report's fields after its leading 48: rows, columns, then height and width in pixels.
/// Cell dimensions are clamped to `MAX_TERM_COLS` x `MAX_TERM_ROWS`.
pub(crate) fn ti_scale_px(px: u64, raw_cells: u64, clamped_cells: u64) -> u32 {
if raw_cells <= clamped_cells || raw_cells == 0 {
px.min(u32::MAX as u64) as u32
} else if px >= raw_cells {
// Preserve exact integer pixels-per-cell (px / raw_cells) without overflow.
((px / raw_cells) * clamped_cells).min(u32::MAX as u64) as u32
} else {
0
}
}

pub(crate) fn ti_resize_event(raw_cols: u64, raw_rows: u64, raw_width: u64, raw_height: u64, inband: bool) -> Event {
let cols: u32 = raw_cols.min(MAX_TERM_COLS as u64) as u32;
let rows: u32 = raw_rows.min(MAX_TERM_ROWS as u64) as u32;
let width: u32 = ti_scale_px(raw_width, raw_cols, cols as u64);
let height: u32 = ti_scale_px(raw_height, raw_rows, rows as u64);
Event::Resize { cols, rows, width, height, inband }
}

pub(crate) fn ti_resize(c: TiCsi, inband: bool) -> Event {
ti_resize_event(c.p2, c.p1, c.p4, c.p3, inband)
}

/// The event of a complete CSI `c` starting at `esc`; bracketed paste is handled by the caller.
/// `form` says how mouse reports count.
pub(crate) fn ti_csi_event(c: TiCsi, esc: u64, form: InputForm, trusted_report: bool) -> Event {
let mods: u8 = ti_mods(c.p1);
let unknown: Event = Event::Unknown(ti_span(esc, c.end));
if c.marker == 0 && c.inter == 0 {
if c.fin == b'u' {
if !ti_is_scalar(c.p0) || (c.p0 >= 0x80 && c.p0 <= 0x9f) || (c.p0 == 0 && !ti_is_text_scalar(c.p2)) {
unknown
} else {
ti_kitty_key(c, form)
}
} else if c.fin == b'~' {
if c.p0 == 27 && c.p2 != 0 {
ti_code_key(c.p2, mods, unknown)
} else {
let k: u32 = ti_tilde_key(c.p0);
if k == 0 {
unknown
} else {
Event::Key { code: k, mods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
}
}
} else if (c.fin == b'$' || c.fin == b'^' || c.fin == b'@') && c.p1 == 0 && c.p2 == 0 {
let k: u32 = ti_tilde_key(c.p0);
let rm: u8 = if c.fin == b'$' {
MOD_SHIFT
} else if c.fin == b'^' {
MOD_CTRL
} else {
MOD_SHIFT | MOD_CTRL
};
if k == 0 {
unknown
} else {
Event::Key { code: k, mods: rm, kind: KEY_PRESS, key: k, us_key: ti_us_key(k, 0, form) }
}
} else if c.fin == b'Z' {
ti_key(KEY_TAB, MOD_SHIFT | mods)
} else if c.fin == b'I' || c.fin == b'O' {
Event::Focus(c.fin == b'I')
} else if c.fin == b't' {
if c.p0 == 48 {
ti_resize(c, true)
} else {
unknown
}
} else if c.fin == b'R' {
// F3 shares CSI R / CSI 1;N R with cursor position reports; ignore under Kitty mode (which sends CSI 13 ~).
if !form.kitty_active && !form.expect_cpr && ((c.p0 == 0 && c.p1 == 0) || (c.p0 == 1 && c.p1 >= 2)) {
let k: u32 = KEY_F1 + 2;
Event::Key { code: k, mods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
} else {
unknown
}
} else if c.fin >= b'a' && c.fin <= b'd' && c.p0 == 0 && c.p1 == 0 {
// rxvt Shift + arrow keys (CSI a..d).
let k: u32 = ti_letter_key(c.fin - 32);
Event::Key { code: k, mods: MOD_SHIFT, kind: KEY_PRESS, key: k, us_key: ti_us_key(k, 0, form) }
} else {
let k: u32 = ti_letter_key(c.fin);
if k == 0 || k == KEY_ENTER {
unknown
} else {
Event::Key { code: k, mods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
}
}
} else if c.marker == b'<' && c.inter == 0 && (c.fin == b'M' || c.fin == b'm') {
ti_mouse(c.p0, c.p1, c.p2, c.fin == b'm', form, unknown)
} else if c.marker == b'?' && c.inter == 0 && c.fin == b'u' {
Event::KittyFlags(c.p0 as u32)
} else if c.marker == b'?' && c.inter == 0 && c.fin == b'c' {
Event::DeviceAttrs
} else if c.marker == b'?' && c.inter == 0 && c.fin == b'n' && c.p0 == 997 && (c.p1 == 1 || c.p1 == 2) {
Event::Background { light: c.p1 == 2, rgb: None }
} else if c.marker == b'?' && c.inter == b'$' && c.fin == b'y' && c.p1 <= 4 {
Event::Mode { mode: c.p0 as u32, value: c.p1 as u8 }
} else if c.marker == 61 && c.inter == 0 && c.fin == 119 {
Event::Frames { n: c.p0 as u32, mark: c.p1 as u32 }
} else if trusted_report && c.marker == 61 && c.inter == 0 && c.fin == b't' && (c.p0 == 48 || c.p0 == 49) {
ti_resize(c, false)
} else {
unknown
}
}

/// Index of the first `ETX` (`0x03`) or `CSI 201 ~` at or after `from`, or `input.len`.
pub(crate) fn ti_find_paste_stop(input: &[u8], from: u64) -> u64 {
{
let mut i: u64 = from;
loop {
if i >= input.len() as u64 {
break input.len() as u64;
}
let hit: u64 = rt::bytes::find_byte2(input, i, input.len() as u64, 3, 27);
if hit >= input.len() as u64 {
break input.len() as u64;
} else if input[hit as usize] == 3 {
break hit;
} else if hit + 6 <= input.len() as u64 && input[(hit + 1) as usize] == 91 && input[(hit + 2) as usize] == 50 && input[(hit + 3) as usize] == 48 && input[(hit + 4) as usize] == 49 && input[(hit + 5) as usize] == 126 {
break hit;
} else {
{
i = hit + 1;
continue;
};
}
}
}
}

/// Index of the first `CSI 201 ~` at or after `from`, or `input.len`.
pub(crate) fn ti_find_paste_end(input: &[u8], from: u64) -> u64 {
{
let mut i: u64 = from;
loop {
if i >= input.len() as u64 {
break input.len() as u64;
}
let hit: u64 = rt::bytes::find_byte(input, i, input.len() as u64, 27);
if hit >= input.len() as u64 {
break input.len() as u64;
} else if hit + 6 <= input.len() as u64 && input[(hit + 1) as usize] == 91 && input[(hit + 2) as usize] == 50 && input[(hit + 3) as usize] == 48 && input[(hit + 4) as usize] == 49 && input[(hit + 5) as usize] == 126 {
break hit;
} else {
{
i = hit + 1;
continue;
};
}
}
}
}

/// Length (`0..=5`) of the longest trailing prefix of `CSI 201 ~` in `input[body..]`.
pub(crate) fn ti_paste_tail_prefix(input: &[u8], body: u64) -> u64 {
let end_seq: [u8; 6] = [27, 91, 50, 48, 49, 126];
let avail: u64 = if input.len() as u64 > body {
input.len() as u64 - body
} else {
0
};
let mut k: u64 = if avail < 5 {
avail
} else {
5
};
while k > 0 {
let start: u64 = input.len() as u64 - k;
let ok: bool = 'find_9: { for j in 0..k {
if input[(start + j) as usize] != end_seq[j as usize] {
break 'find_9 false;
}
}
true
 };
if ok {
return k;
}
k -= 1;
}
0
}

/// The paste whose text starts at `body` (just after `CSI 200 ~`); pending until `CSI 201 ~`.
/// `ETX` (`0x03`) marks the paste aborted (`d.overflow = true`) and drains bounded (keeping at
/// most 5 trailing bytes) through `CSI 201 ~` (or `final`), yielding `Event.Unknown` without
/// leaking remaining pasted bytes as keystrokes; payloads past `PASTE_MAX_BYTES` drain the same
/// way. If neither terminator arrives before `PASTE_TIMEOUT_NS`, `decoder_expire`
/// (`ti_end_string`) returns `()`, discarding scanned bytes through `seen` and clearing
/// `d.overflow`, while `ti_next_input` / `next_event_at` returns `Event.None` when no unread
/// bytes follow `seen` (and decodes any bytes appended past `seen` via `ti_stream_key`).
pub(crate) fn ti_paste(input: &[u8], d: &mut Decoder, body: u64, final_: bool) -> Event {
let cur: u64 = if d.scan > body {
d.scan
} else {
body
};
let stop: u64 = {
let mut i: u64 = cur;
loop {
let hit: u64 = if d.overflow {
ti_find_paste_end(input, i)
} else {
ti_find_paste_stop(input, i)
};
if hit < input.len() as u64 && input[hit as usize] == 3 {
d.overflow = true;
{
i = hit + 1;
continue;
};
}
break hit;
}
};
if stop < input.len() as u64 {
let start: u64 = d.at;
let over: bool = d.overflow || (stop > body && stop - body > PASTE_MAX_BYTES);
d.at = stop + 6;
d.scan = 0;
d.overflow = false;
if over {
Event::Unknown(ti_span(start, stop + 6))
} else {
Event::Paste(ti_span(body, stop))
}
} else if final_ {
let start: u64 = d.at;
let over: bool = d.overflow || (input.len() as u64 > body && input.len() as u64 - body > PASTE_MAX_BYTES);
d.at = input.len() as u64;
d.scan = 0;
d.overflow = false;
if over {
Event::Unknown(ti_span(start, input.len() as u64))
} else {
Event::Paste(ti_span(body, input.len() as u64))
}
} else if d.overflow || (input.len() as u64 > body && input.len() as u64 - body - ti_paste_tail_prefix(input, body) > PASTE_MAX_BYTES) {
d.overflow = true;
let keep_raw: u64 = if input.len() > 5 {
input.len() as u64 - 5
} else {
body
};
let keep: u64 = if keep_raw < body {
body
} else {
keep_raw
};
if keep > d.at {
d.at = keep;
}
d.scan = d.at;
Event::None
} else {
d.scan = if input.len() as u64 > body + 5 {
input.len() as u64 - 5
} else {
body
};
Event::None
}
}

/// The sequence that starts with `ESC` at `esc`. Sets `drain_csi` when a CSI exceeds `TI_CSI_MAX`
/// or an SS3 parameter run is oversized or malformed.
pub(crate) fn ti_escape(input: &[u8], after: &mut u64, drain_csi: &mut bool, esc: u64, final_: bool, form: InputForm, trusted_report: bool) -> Event {
if esc + 1 >= input.len() as u64 {
if final_ {
*after = esc + 1;
ti_key(KEY_ESCAPE, 0)
} else {
Event::None
}
} else {
let b: u8 = input[(esc + 1) as usize];
if b == b'[' {
// Linux console F1..F5: ESC [ [ A..E (must check before ti_parse_csi eats '[' as final).
if esc + 2 < input.len() as u64 && input[(esc + 2) as usize] == b'[' {
if esc + 3 >= input.len() as u64 {
if final_ {
*after = input.len() as u64;
return Event::Unknown(ti_span(esc, input.len() as u64));
}
return Event::None;
}
let fb: u8 = input[(esc + 3) as usize];
if fb >= b'A' && fb <= b'E' {
*after = esc + 4;
return ti_key(KEY_F1 + (fb - b'A') as u32, 0);
}
if fb < 0x20 || fb == 0x7f {
*after = esc + 3;
return Event::Unknown(ti_span(esc, esc + 3));
}
*after = esc + 4;
return Event::Unknown(ti_span(esc, esc + 4));
}
let c: TiCsi = ti_parse_csi(input, esc + 2);
if c.fin == 0 {
if !final_ {
Event::None
} else if esc + 2 == input.len() as u64 {
*after = input.len() as u64;
ti_key(91, MOD_ALT)
} else {
*after = input.len() as u64;
Event::Unknown(ti_span(esc, input.len() as u64))
}
} else if c.fin == 1 {
*after = if c.end > esc + 2 {
c.end
} else {
esc + 2
};
Event::Unknown(ti_span(esc, *after))
} else if c.fin == 2 {
*after = c.end;
*drain_csi = true;
Event::Unknown(ti_span(esc, *after))
} else if c.marker == 0 && c.inter == 0 && c.fin == b'~' && c.p0 == 200 && !c.extra_nonzero && c.p1 == 0 && c.p2 == 0 && c.p3 == 0 && c.p4 == 0 && c.sub1 == 0 && c.shifted == 0 && c.base == 0 {
*after = c.end;
Event::Paste(ti_span(c.end, c.end))
} else if c.marker == 0 && c.inter == 0 && c.fin == b'M' && c.end == esc + 3 {
// Legacy X10 mouse: ESC [ M Cb Cx Cy (3 raw bytes follow).
if c.end + 3 > input.len() as u64 {
if !final_ {
Event::None
} else {
*after = input.len() as u64;
Event::Unknown(ti_span(esc, input.len() as u64))
}
} else {
let b0: u8 = input[c.end as usize];
let b1: u8 = input[(c.end + 1) as usize];
let b2: u8 = input[(c.end + 2) as usize];
let cb: u64 = ((b0 as u64 + 256 - 32) & 0xff);
let col: u64 = ((b1 as u64 + 256 - 33) & 0xff) + 1;
let row: u64 = ((b2 as u64 + 256 - 33) & 0xff) + 1;
let release: bool = (cb & 3) == 3 && (cb & 96) == 0;
*after = c.end + 3;
ti_mouse(cb, col, row, release, form, Event::Unknown(ti_span(esc, *after)))
}
} else {
*after = c.end;
ti_csi_event(c, esc, form, trusted_report)
}
} else if b == b'O' {
if esc + 2 >= input.len() as u64 {
if final_ {
*after = input.len() as u64;
ti_typed(79, MOD_ALT)
} else {
Event::None
}
} else {
// SS3: ESC O [mods] final (accepts optional digits and ';' modifier prefix so e.g. ESC O 1;2 A never leaks).
let mut i: u64 = esc + 2;
let p_limit: u64 = esc + 18;
let mut p0: u64 = 0;
let mut p1: u64 = 0;
let mut seen_semi: bool = false;
while i < input.len() as u64 && i < p_limit {
let ch: u8 = input[i as usize];
if ch >= 48 && ch <= 57 {
if seen_semi {
if p1 < 1000 {
p1 = p1 * 10 + (ch - 48) as u64;
}
} else {
if p0 < 1000 {
p0 = p0 * 10 + (ch - 48) as u64;
}
}
i = i + 1;
} else if ch == b';' && !seen_semi {
seen_semi = true;
i = i + 1;
} else {
break;
}
}
if i >= p_limit {
*after = i;
*drain_csi = true;
Event::Unknown(ti_span(esc, *after))
} else if i >= input.len() as u64 {
if !final_ {
Event::None
} else {
*after = input.len() as u64;
Event::Unknown(ti_span(esc, input.len() as u64))
}
} else {
let fin: u8 = input[i as usize];
if fin >= 0x20 && fin <= 0x3f {
*after = i;
*drain_csi = true;
Event::Unknown(ti_span(esc, *after))
} else if fin < 0x40 || fin > 0x7e {
*after = i;
Event::Unknown(ti_span(esc, *after))
} else {
*after = i + 1;
let mods: u8 = ti_mods(if seen_semi {
p1
} else {
p0
});
let kp: u32 = if fin == b'X' {
61
} else if fin == b'j' {
42
} else if fin == b'k' {
43
} else if fin == b'l' {
44
} else if fin == b'm' {
45
} else if fin == b'n' {
46
} else if fin == b'o' {
47
} else if fin >= b'p' && fin <= b'y' {
48 + (fin - b'p') as u32
} else {
0
};
if kp != 0 {
ti_typed(kp, mods)
} else if fin >= b'a' && fin <= b'd' {
ti_key(ti_letter_key(fin - 32), mods | MOD_CTRL)
} else {
let k: u32 = ti_letter_key(fin);
if k == 0 {
Event::Unknown(ti_span(esc, *after))
} else {
ti_key(k, mods)
}
}
}
}
}
} else {
let mut at: u64 = esc + 1;
let ev: Event = ti_plain(input, &mut at, MOD_ALT, final_);
if at > esc + 1 {
*after = at;
}
match ev {
Event::Unknown(..) => Event::Unknown(ti_span(esc, *after)),
other => other,
}
}
}
}
