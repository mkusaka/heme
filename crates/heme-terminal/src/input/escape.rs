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
pub(crate) has_semi: bool,
pub(crate) p0: u64,
pub(crate) p1: u64,
pub(crate) p2: u64,
pub(crate) p3: u64,
pub(crate) p4: u64,
pub(crate) sub1: u64,
pub(crate) shifted: u64,
pub(crate) base: u64,
pub(crate) text_off: u64,
pub(crate) text_end: u64,
pub(crate) has_more_text: bool,
pub(crate) end: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TiCprScan {
NotCpr,
Partial,
Complete(u64),
}

/// Scans `input[at..]` (within `TI_CSI_MAX` bytes) for an xterm cursor-position report
/// (`CSI row ; col R` with 1-based decimal coordinates `1..=65535`).
pub(crate) fn ti_scan_cpr(input: &[u8], at: u64) -> TiCprScan {
let n = if input.len() as u64 > at {
input.len() as u64 - at
} else {
0
};
if n < 2 || input[at as usize] != 27 || input[(at + 1) as usize] != b'[' {
return TiCprScan::NotCpr;
}
let limit = (input.len() as u64).min(at + TI_CSI_MAX);
let mut semis: u64 = 0;
let mut field_digits: u64 = 0;
let mut row: u64 = 0;
let mut col: u64 = 0;
for i in (at + 2)..limit {
let b = input[i as usize];
if b.is_ascii_digit() {
let d = (b - 48) as u64;
if semis == 0 {
row = if row > 65535 {
65536
} else {
row * 10 + d
};
} else {
col = if col > 65535 {
65536
} else {
col * 10 + d
};
}
field_digits += 1;
} else if b == b';' {
if field_digits == 0 || semis != 0 || row == 0 || row > 65535 {
return TiCprScan::NotCpr;
}
semis = 1;
field_digits = 0;
} else if b == b'R' {
if semis == 1 && field_digits > 0 && col >= 1 && col <= 65535 {
return TiCprScan::Complete(i + 1);
}
return TiCprScan::NotCpr;
} else {
return TiCprScan::NotCpr;
}
}
if n < TI_CSI_MAX && ((semis == 0 && row <= 65535) || (semis == 1 && col <= 65535)) {
TiCprScan::Partial
} else {
TiCprScan::NotCpr
}
}

/// Parses the CSI whose parameters start at `from` with exclusive byte bound `limit`. `fin` is 0
/// when the input ends first, 1 when a non-CSI byte interrupts the sequence, and 2 when `i >= limit`
/// (the caller drains the remaining parameter/intermediate bytes through the final byte).
/// For SGR mouse (`marker == '<'`), leading `'-'` on coordinate fields 1 and 2 clamps to 0, and
/// anything other than three non-empty `;`-separated fields (no `:`) sets `inter` to `0xff`.
pub(crate) fn ti_parse_csi_bounded(input: &[u8], from: u64, limit: u64) -> TiCsi {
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
let mut c: TiCsi = TiCsi { marker, inter: 0, fin: 0, extra_nonzero: false, has_semi: false, p0: 0, p1: 0, p2: 0, p3: 0, p4: 0, sub1: 0, shifted: 0, base: 0, end: input.len() as u64, text_off: 0, text_end: 0, has_more_text: false };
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
// SGR mouse requires three non-empty ';'-separated fields (no ':'); neg is only set
// when marker == '<', so this also rejects bare '-' and '-n:' coordinates.
if marker == b'<' && (!has_digit || b == 0x3a || (b == 0x3b && field >= 2) || (b >= 0x40 && field != 2)) {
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
if field == 1 {
c.text_off = i + 1;
} else if field == 2 {
c.text_end = i;
}
c.has_semi = true;
{
(i, field, sub, cur, neg, has_digit) = (i + 1, field + 1, 0, 0, false, false);
continue;
};
} else if b == 0x3a {
if field == 2 {
c.has_more_text = true;
}
{
(i, sub, cur, neg, has_digit) = (i + 1, sub + 1, 0, false, false);
continue;
};
} else {
if field == 2 {
c.text_end = i;
}
c.fin = b;
c.end = i + 1;
break;
}
} else if b == 0x24 && marker == 0 && c.inter == 0 && field == 0 && sub == 0 && has_digit && !neg && ti_tilde_key(cur, Options { esc_timeout_ns: ESC_TIMEOUT_NS, max_string_bytes: 128, streaming_paste: false, eight_bit_meta: false, preserve_kitty_code: false, keep_lock_mods: false, menu_on_29: false }) != 0 {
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

/// Parses a standard `ESC [` CSI whose parameters start at `from` (`esc + 2`).
pub(crate) fn ti_parse_csi(input: &[u8], from: u64) -> TiCsi {
ti_parse_csi_bounded(input, from, from - 2 + TI_CSI_MAX)
}

/// Key for a `CSI n ~` code: Home, Insert, Delete, End, PgUp, PgDn, F1..F20, keypad Begin;
/// 0 when unknown. With `opts.menu_on_29`, code 29 is Menu (57363) instead of F16.
pub(crate) fn ti_tilde_key(n: u64, opts: Options) -> u32 {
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
} else if n == 28 {
KEY_F1 + 14
} else if n == 29 {
if opts.menu_on_29 {
KEY_MENU
} else {
KEY_F1 + 15
}
} else if n >= 31 && n <= 34 {
KEY_F1 + (n - 15) as u32
} else if n == KEY_KP_BEGIN as u64 {
KEY_KP_BEGIN
} else {
0
}
}

/// Decodes xterm `modifyOtherKeys` `CSI 27 ; mods ; code ~`, mapping C0 and DEL to the
/// canonical Escape/Enter/Tab/Backspace keys; private-use scalars stay typed characters.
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

/// Lowest pressed mouse button bit (0..2 or 4..7) in `held`, or 3 if none are held.
pub(crate) fn ti_lowest_held(held: u8) -> u8 {
let active = held & 0xf7;
if active == 0 {
3
} else {
active.trailing_zeros() as u8
}
}

/// Key for a letter-final CSI or SS3 key (`A`..`D` arrows, `E` keypad Begin, `H`/`F` Home/End,
/// `P`..`S` F1..F4, `M` keypad Enter); 0 when unknown.
pub(crate) fn ti_letter_key(f: u8) -> u32 {
if f == b'A' {
KEY_UP
} else if f == b'B' {
KEY_DOWN
} else if f == b'C' {
KEY_RIGHT
} else if f == b'D' {
KEY_LEFT
} else if f == b'E' {
KEY_KP_BEGIN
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
/// shift, is matched). Any modifiers; check `mods` for a chord. With
/// `Decoder.Options.preserve_kitty_code`, `Event.Key.code` holds the raw Kitty codepoint rather
/// than associated text, so inspect `Decoder.last_text` (or queued `key == 0` events) for typed text.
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
let placed: Option<u64> = 'find_3: { for i in 0..binds.len() as u64 {
if let KeyBind::AtUsKey(at) = binds[i as usize] && self.at_us_key(at) {
break 'find_3 Some(i);
}
}
None
 };
if matches!(placed, Some(_)) {
placed
} else {
'find_5: { for i in 0..binds.len() as u64 {
if let KeyBind::Types(c) = binds[i as usize] && self.types(c) {
break 'find_5 Some(i);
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
if release && held != 3 {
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

/// Decodes an X10 mouse report starting at `start` whose 3 raw payload bytes (`Cb Cx Cy`) begin at
/// `payload`. Treats `0x00..=0x1f` in `Cb` and `0x01..=0x1f` in `Cx`/`Cy` as an interrupted report
/// and aborts before that byte so a truncated report does not swallow a following keystroke (such
/// as `Ctrl+Space`, `Ctrl+C`, or `ESC`); older terminals that wrap X10 coordinates past 223 into
/// `0x01..=0x1f` instead of clamping or using SGR 1006 are not supported on this path. Keeps `0x00`
/// in `Cx`/`Cy` (xterm's past-end coordinate marker for 223) and `0x7f` (94). X10 coordinates are
/// always cells, and an unpaired release defaults to button 0 because X10 omits the released
/// button number.
pub(crate) fn decode_x10_mouse(input: &[u8], start: u64, payload: u64, final_: bool, form: InputForm) -> TiPiece {
let have = input.len() as u64 - payload;
let avail = payload + have.min(3);
for k in payload..avail {
let pb = input[k as usize];
if pb <= 0x1f && (pb != 0 || k == payload) {
return TiPiece { ev: Event::Unknown(ti_span(start, k)), n: k - start, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
}
if have < 3 {
if !final_ {
return TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
return TiPiece { ev: Event::Unknown(ti_span(start, input.len() as u64)), n: input.len() as u64 - start, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
let cb: u64 = (input[payload as usize] as u64 + 256 - 32) & 0xff;
let col: u64 = ((input[(payload + 1) as usize] as u64 + 256 - 33) & 0xff) + 1;
let row: u64 = ((input[(payload + 2) as usize] as u64 + 256 - 33) & 0xff) + 1;
// Exclude motion (32), wheel (64), and extra-button (128) bits so cb=131 stays a press.
let release = (cb & 0xe3) == 3;
let mut xf = form;
xf.pixels = false;
if release && ti_lowest_held(xf.held_buttons) == 3 {
xf.held_buttons = 1;
}
let after = payload + 3;
TiPiece { ev: ti_mouse(cb, col, row, release, xf, Event::Unknown(ti_span(start, after))), n: after - start, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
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
/// `form` says how mouse reports count; `opts` tunes optional grammar (menu, lock mods, Kitty).
pub(crate) fn ti_csi_event(c: TiCsi, esc: u64, form: InputForm, trusted_report: bool, opts: Options) -> Event {
let mods = ti_mods(c.p1, opts);
let unknown: Event = Event::Unknown(ti_span(esc, c.end));
if c.marker == 0 && c.inter == 0 {
if c.fin == b'u' {
if !ti_is_scalar(c.p0) || (c.p0 >= 0x80 && c.p0 <= 0x9f) || (c.p0 == 0 && !ti_is_text_scalar(c.p2)) {
unknown
} else {
ti_kitty_key(c, form, opts)
}
} else if c.fin == b'~' {
if c.p0 == 27 && c.p2 != 0 {
ti_code_key(c.p2, mods, unknown)
} else {
let k = ti_tilde_key(c.p0, opts);
if k == 0 {
unknown
} else {
Event::Key { code: k, mods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
}
}
} else if (c.fin == b'$' || c.fin == b'^' || c.fin == b'@') && c.p1 == 0 && c.p2 == 0 {
let k = ti_tilde_key(c.p0, opts);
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
let lmods = if c.has_semi {
mods
} else {
ti_mods(c.p0, opts)
};
ti_key(KEY_TAB, MOD_SHIFT | lmods)
} else if c.fin == b'I' || c.fin == b'O' {
if c.end == esc + 3 {
Event::Focus(c.fin == b'I')
} else {
unknown
}
} else if c.fin == b't' {
if c.p0 == 48 {
ti_resize(c, true)
} else {
unknown
}
} else if c.fin == b'R' {
// F3 shares CSI R / CSI 1;N R / CSI N R with cursor position reports; bound modifiers to <= 256
// so wide-terminal row-1 CPRs (e.g. CSI 1;300 R) stay Unknown/CPR, and ignore under Kitty mode.
if !form.kitty_active && ((c.p0 <= 256 && !c.has_semi) || (!form.expect_cpr && c.p0 == 1 && c.p1 >= 2 && c.p1 <= 256)) {
let k = KEY_F1 + 2;
let lmods = if c.has_semi {
mods
} else {
ti_mods(c.p0, opts)
};
Event::Key { code: k, mods: lmods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
} else {
unknown
}
} else if c.fin >= b'a' && c.fin <= b'e' {
// rxvt Shift + arrows/keypad Begin (CSI a..e); modifier may be in field 0 (single-field) or field 1.
let mfield = if c.has_semi {
c.p1
} else {
c.p0
};
let k = ti_letter_key(c.fin - 32);
Event::Key { code: k, mods: ti_mods(mfield, opts) | MOD_SHIFT, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
} else {
let k = ti_letter_key(c.fin);
if k == 0 || k == KEY_ENTER {
unknown
} else {
// Older terminals put the modifier in the single parameter field (CSI 5 A -> Ctrl+Up).
let lmods = if c.has_semi {
mods
} else {
ti_mods(c.p0, opts)
};
Event::Key { code: k, mods: lmods, kind: ti_kind(c.sub1), key: k, us_key: ti_us_key(k, 0, form) }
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

/// Bracketed-paste closing delimiter (`CSI 201 ~`).
pub(crate) const TI_PASTE_END: [u8; 6] = [27, 91, 50, 48, 49, 126];

/// Length (`0..=5`) of the longest trailing prefix of `CSI 201 ~` in `input[body..]`.
pub(crate) fn ti_paste_tail_prefix(input: &[u8], body: u64) -> u64 {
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
let ok: bool = 'find_11: { for j in 0..k {
if input[(start + j) as usize] != TI_PASTE_END[j as usize] {
break 'find_11 false;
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum TiStreamEnd {
More,
Final,
}

/// Maximum payload length for one streaming paste chunk, reserving `TI_CSI_MAX` for the longest
/// accepted opener plus 6 bytes for `CSI 201 ~` so `Decoder.last_span` never truncates.
pub(crate) const TI_PASTE_CHUNK_MAX: u64 = TI_SPAN_MAX - TI_CSI_MAX - 6;

/// Records streaming-paste chunk metadata directly on `d` while preserving `flags` in `d.paste_flags`.
#[inline]
pub(crate) fn ti_set_paste_meta(d: &mut Decoder, raw_span: Span, start: bool, flags: u8) {
ti_set_meta(d, raw_span, if start {
Some(RawProtocol::Csi)
} else {
None
}, false, ti_span(0, 0));
d.paste_flags = flags;
}

/// Resolves held partial `CSI 201 ~` segments preserved across out-of-band host reports during
/// streaming paste: closes on match, waits on viable continuation, or flushes segments losslessly.
pub(crate) fn ti_stream_paste_held(input: &[u8], d: &mut Decoder, end_mode: TiStreamEnd) -> Event {
let start = !d.paste_started;
let cur_b = if d.paste_resume_at > input.len() as u64 {
input.len() as u64
} else {
d.paste_resume_at
};
if !d.paste_seg_flushing {
let held = (d.paste_seg_len as u64).min(5);
let need = 6 - held;
let avail = input.len() as u64 - cur_b;
let check = avail.min(need);
let matches = 'find_13: { for j in 0..check {
if input[(cur_b + j) as usize] != TI_PASTE_END[(held + j) as usize] {
break 'find_13 false;
}
}
true
 };
if matches {
if avail >= need {
if cur_b > TI_SPAN_MAX {
return Event::None;
}
let flags = (if start {
PASTE_START
} else {
0
}) | PASTE_END;
ti_clear_paste_state(d);
d.at = cur_b + need;
d.scan = 0;
ti_set_paste_meta(d, ti_span(cur_b, cur_b + need), start, flags);
return Event::Paste(ti_span(cur_b, cur_b));
}
if matches!(end_mode, TiStreamEnd::More) {
return Event::None;
}
}
d.paste_seg_flushing = true;
}
let seg0_off = d.paste_seg_off[0].min(input.len() as u64);
let seg0_end = d.paste_seg_end[0].min(input.len() as u64);
if seg0_off > TI_SPAN_MAX {
return Event::None;
}
let seg_span = ti_span(seg0_off, seg0_end);
let rem = d.paste_seg_n - 1;
for k in 0..rem as u64 {
d.paste_seg_off[k as usize] = d.paste_seg_off[(k + 1) as usize];
d.paste_seg_end[k as usize] = d.paste_seg_end[(k + 1) as usize];
}
d.paste_seg_n = rem;
if rem > 0 {
let popped = if seg0_end > seg0_off {
seg0_end - seg0_off
} else {
0
};
d.paste_seg_len = if d.paste_seg_len as u64 > popped {
(d.paste_seg_len as u64 - popped) as u8
} else {
0
};
d.at = d.paste_seg_off[0].min(input.len() as u64);
d.scan = cur_b;
let flags: u8 = if start {
PASTE_START
} else {
0
};
d.paste_started = true;
ti_set_paste_meta(d, seg_span, start, flags);
return Event::Paste(seg_span);
}
d.paste_seg_len = 0;
d.paste_resume_at = 0;
d.paste_seg_flushing = false;
if matches!(end_mode, TiStreamEnd::Final) && cur_b == input.len() as u64 {
let flags = (if start {
PASTE_START
} else {
0
}) | PASTE_END;
d.paste_started = false;
d.paste_streaming = false;
d.at = cur_b;
d.scan = 0;
ti_set_paste_meta(d, seg_span, start, flags);
return Event::Paste(seg_span);
}
d.at = cur_b;
d.scan = cur_b;
let flags: u8 = if start {
PASTE_START
} else {
0
};
d.paste_started = true;
ti_set_paste_meta(d, seg_span, start, flags);
Event::Paste(seg_span)
}

/// Streaming-paste path: no size cap, no timeout, opaque payload including ETX. Emits payload
/// chunks as `Event.Paste` with `Decoder.paste_flags` (`PASTE_START` on the first chunk,
/// `PASTE_END` on the chunk that consumes `CSI 201 ~` or final input). A trailing partial
/// `CSI 201 ~` stays unread for the next call, and each emitted chunk fits within
/// `TI_PASTE_CHUNK_MAX` (callers must compact before live offsets exceed `TI_SPAN_MAX`).
pub(crate) fn ti_stream_paste(input: &[u8], d: &mut Decoder, body: u64, end_mode: TiStreamEnd) -> Event {
if d.paste_seg_n > 0 {
return ti_stream_paste_held(input, d, end_mode);
}
let start = !d.paste_started;
let raw_start = if d.at > input.len() as u64 {
input.len() as u64
} else {
d.at
};
let b = if body > input.len() as u64 {
input.len() as u64
} else {
body
};
if b > TI_SPAN_MAX {
return Event::None;
}
let stop = ti_find_paste_end(input, b);
if stop < input.len() as u64 {
if stop - b > TI_PASTE_CHUNK_MAX {
let chunk_end = b + TI_PASTE_CHUNK_MAX;
let flags: u8 = if start {
PASTE_START
} else {
0
};
d.paste_started = true;
d.at = chunk_end;
d.scan = chunk_end;
ti_set_paste_meta(d, ti_span(raw_start, chunk_end), start, flags);
return Event::Paste(ti_span(b, chunk_end));
}
let flags = (if start {
PASTE_START
} else {
0
}) | PASTE_END;
d.paste_started = false;
d.paste_streaming = false;
d.at = stop + 6;
d.scan = 0;
ti_set_paste_meta(d, ti_span(raw_start, stop + 6), start, flags);
Event::Paste(ti_span(b, stop))
} else if matches!(end_mode, TiStreamEnd::Final) {
if input.len() as u64 - b > TI_PASTE_CHUNK_MAX {
let chunk_end = b + TI_PASTE_CHUNK_MAX;
let flags: u8 = if start {
PASTE_START
} else {
0
};
d.paste_started = true;
d.at = chunk_end;
d.scan = chunk_end;
ti_set_paste_meta(d, ti_span(raw_start, chunk_end), start, flags);
return Event::Paste(ti_span(b, chunk_end));
}
// Final input closes an unterminated streaming paste cleanly so the decoder returns to Key.
let flags = (if start {
PASTE_START
} else {
0
}) | PASTE_END;
d.paste_started = false;
d.paste_streaming = false;
d.at = input.len() as u64;
d.scan = 0;
ti_set_paste_meta(d, ti_span(raw_start, input.len() as u64), start, flags);
Event::Paste(ti_span(b, input.len() as u64))
} else {
let keep = ti_paste_tail_prefix(input, b);
let raw_end = if input.len() as u64 > keep {
input.len() as u64 - keep
} else {
b
};
let emit_end = if raw_end > b && raw_end - b > TI_PASTE_CHUNK_MAX {
b + TI_PASTE_CHUNK_MAX
} else {
raw_end
};
if emit_end > b {
let flags: u8 = if start {
PASTE_START
} else {
0
};
d.paste_started = true;
d.at = emit_end;
d.scan = emit_end;
ti_set_paste_meta(d, ti_span(raw_start, emit_end), start, flags);
Event::Paste(ti_span(b, emit_end))
} else if start && b == input.len() as u64 {
d.paste_started = true;
d.at = b;
d.scan = b;
ti_set_paste_meta(d, ti_span(raw_start, b), true, PASTE_START);
Event::Paste(ti_span(b, b))
} else {
Event::None
}
}
}

/// The paste whose text starts at `body` (just after `CSI 200 ~`); pending until `CSI 201 ~`.
/// `ETX` (`0x03`) marks the paste aborted (`d.overflow = true`) and drains bounded (keeping at
/// most 5 trailing bytes) through `CSI 201 ~` (or `final`), yielding `Event.Unknown` without
/// leaking remaining pasted bytes as keystrokes; payloads past `PASTE_MAX_BYTES` drain the same
/// way. If neither terminator arrives before `PASTE_TIMEOUT_NS`, `decoder_expire`
/// (`ti_end_string`) returns `()`, discarding scanned bytes through `seen` and clearing
/// `d.overflow`, while `ti_next_input` / `next_event_at` returns `Event.None` when no unread
/// bytes follow `seen` (and decodes any bytes appended past `seen` via `ti_stream_key`).
pub(crate) fn ti_paste(input: &[u8], d: &mut Decoder, body: u64, end_mode: TiStreamEnd) -> Event {
if d.paste_streaming {
return ti_stream_paste(input, d, body, end_mode);
}
let final_ = matches!(end_mode, TiStreamEnd::Final);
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
ti_discard_over(d);
{
i = hit + 1;
continue;
};
}
break hit;
}
};
if stop < input.len() as u64 {
let start = d.at;
if stop > body && stop - body > PASTE_MAX_BYTES {
ti_discard_over(d);
}
let over = d.overflow;
d.at = stop + 6;
d.scan = 0;
d.overflow = false;
let raw_span = ti_span(start, stop + 6);
ti_set_meta(d, raw_span, Some(RawProtocol::Csi), false, ti_span(0, 0));
d.last_overflow = over;
if over {
Event::Unknown(raw_span)
} else {
Event::Paste(ti_span(body, stop))
}
} else if final_ {
let start = d.at;
if input.len() as u64 > body && input.len() as u64 - body > PASTE_MAX_BYTES {
ti_discard_over(d);
}
let over = d.overflow;
d.at = input.len() as u64;
d.scan = 0;
d.overflow = false;
let raw_span = ti_span(start, input.len() as u64);
ti_set_meta(d, raw_span, Some(RawProtocol::Csi), false, ti_span(0, 0));
d.last_overflow = over;
if over {
Event::Unknown(raw_span)
} else {
Event::Paste(ti_span(body, input.len() as u64))
}
} else if d.overflow || (input.len() as u64 > body && input.len() as u64 - body - ti_paste_tail_prefix(input, body) > PASTE_MAX_BYTES) {
ti_discard_over(d);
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

/// Decodes the escape sequence starting at `esc`, returning its event, consumed length, protocol,
/// drain family (`Csi` or `Ss3` on overlong/malformed runs), CPR flag, and Kitty text field bounds.
pub(crate) fn ti_escape(input: &[u8], esc: u64, final_: bool, form: InputForm, trusted_report: bool, opts: Options) -> TiPiece {
if esc + 1 >= input.len() as u64 {
if final_ {
TiPiece { ev: ti_key(KEY_ESCAPE, 0), n: 1, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
} else {
let b: u8 = input[(esc + 1) as usize];
if b == b'[' {
// Linux console F1..F5: ESC [ [ A..E, and PuTTY's ESC [ [ n ~ keys.
if esc + 2 < input.len() as u64 && input[(esc + 2) as usize] == b'[' {
if esc + 3 >= input.len() as u64 {
if final_ {
return TiPiece { ev: Event::Unknown(ti_span(esc, input.len() as u64)), n: input.len() as u64 - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
return TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
let fb: u8 = input[(esc + 3) as usize];
if fb >= b'A' && fb <= b'E' {
return TiPiece { ev: ti_key(KEY_F1 + (fb - b'A') as u32, 0), n: 4, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
if fb < 0x20 || fb == 0x7f {
return TiPiece { ev: Event::Unknown(ti_span(esc, esc + 3)), n: 3, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
if fb.is_ascii_digit() || fb == b';' {
let bc = ti_parse_csi_bounded(input, esc + 3, esc + TI_CSI_MAX);
if bc.fin == 0 {
if !final_ {
return TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
return TiPiece { ev: Event::Unknown(ti_span(esc, input.len() as u64)), n: input.len() as u64 - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
} else if bc.fin == 1 {
let after = if bc.end > esc + 3 {
bc.end
} else {
esc + 3
};
return TiPiece { ev: Event::Unknown(ti_span(esc, after)), n: after - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
} else if bc.fin == 2 {
return TiPiece { ev: Event::Unknown(ti_span(esc, bc.end)), n: bc.end - esc, proto: Some(RawProtocol::Csi), drain_proto: Some(RawProtocol::Csi), is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
if bc.marker == 0 && bc.inter == 0 && bc.fin == b'~' {
let k = ti_tilde_key(bc.p0, opts);
if k != 0 {
return TiPiece { ev: Event::Key { code: k, mods: ti_mods(bc.p1, opts), kind: ti_kind(bc.sub1), key: k, us_key: ti_us_key(k, 0, form) }, n: bc.end - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
}
return TiPiece { ev: Event::Unknown(ti_span(esc, bc.end)), n: bc.end - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
return TiPiece { ev: Event::Unknown(ti_span(esc, esc + 4)), n: 4, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false };
}
let c: TiCsi = ti_parse_csi(input, esc + 2);
if c.fin == 0 {
if !final_ {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if esc + 2 == input.len() as u64 {
TiPiece { ev: ti_key(91, MOD_ALT), n: input.len() as u64 - esc, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
TiPiece { ev: Event::Unknown(ti_span(esc, input.len() as u64)), n: input.len() as u64 - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
} else if c.fin == 1 {
let after = if c.end > esc + 2 {
c.end
} else {
esc + 2
};
TiPiece { ev: Event::Unknown(ti_span(esc, after)), n: after - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if c.fin == 2 {
TiPiece { ev: Event::Unknown(ti_span(esc, c.end)), n: c.end - esc, proto: Some(RawProtocol::Csi), drain_proto: Some(RawProtocol::Csi), is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if c.marker == 0 && c.inter == 0 && c.fin == b'~' && c.p0 == 200 && !c.extra_nonzero && c.p1 == 0 && c.p2 == 0 && c.p3 == 0 && c.p4 == 0 && c.sub1 == 0 && c.shifted == 0 && c.base == 0 {
TiPiece { ev: Event::Paste(ti_span(c.end, c.end)), n: c.end - esc, proto: Some(RawProtocol::Csi), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if c.marker == 0 && c.inter == 0 && c.fin == b'M' && c.end == esc + 3 {
decode_x10_mouse(input, esc, c.end, final_, form)
} else {
let ev = ti_csi_event(c, esc, form, trusted_report, opts);
let is_cpr = c.marker == 0 && c.inter == 0 && c.fin == b'R' && matches!(ev, Event::Unknown(_)) && (match ti_scan_cpr(input, esc) {
TiCprScan::Complete(end) => end == c.end,
_ => false,
});
let is_kitty = c.marker == 0 && c.inter == 0 && c.fin == b'u' && matches!(ev, Event::Key { .. });
TiPiece { ev, n: c.end - esc, proto: Some(RawProtocol::Csi), is_cpr, kitty_text_off: if is_kitty && c.text_end > c.text_off {
c.text_off - esc
} else {
0
}, kitty_text_end: if is_kitty && c.text_end > c.text_off {
c.text_end - esc
} else {
0
}, kitty_more_text: is_kitty && c.has_more_text, drain_proto: None }
}
} else if b == b'O' {
if esc + 2 >= input.len() as u64 {
if final_ {
TiPiece { ev: ti_typed(79, MOD_ALT), n: input.len() as u64 - esc, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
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
i += 1;
} else if ch == b';' && !seen_semi {
seen_semi = true;
i += 1;
} else {
break;
}
}
if i >= p_limit {
TiPiece { ev: Event::Unknown(ti_span(esc, i)), n: i - esc, proto: Some(RawProtocol::Ss3), drain_proto: Some(RawProtocol::Ss3), is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if i >= input.len() as u64 {
if !final_ {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
TiPiece { ev: Event::Unknown(ti_span(esc, input.len() as u64)), n: input.len() as u64 - esc, proto: Some(RawProtocol::Ss3), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
} else {
let fin: u8 = input[i as usize];
if fin >= 0x20 && fin <= 0x3f {
TiPiece { ev: Event::Unknown(ti_span(esc, i)), n: i - esc, proto: Some(RawProtocol::Ss3), drain_proto: Some(RawProtocol::Ss3), is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if fin < 0x40 || fin > 0x7e {
TiPiece { ev: Event::Unknown(ti_span(esc, i)), n: i - esc, proto: Some(RawProtocol::Ss3), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
let after = i + 1;
let mods = ti_mods(if seen_semi {
p1
} else {
p0
}, opts);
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
let ev: Event = if kp != 0 {
ti_typed(kp, mods)
} else if fin >= b'a' && fin <= b'e' {
ti_key(ti_letter_key(fin - 32), mods | MOD_CTRL)
} else {
let k: u32 = ti_letter_key(fin);
if k == 0 {
Event::Unknown(ti_span(esc, after))
} else {
ti_key(k, mods)
}
};
TiPiece { ev, n: after - esc, proto: Some(RawProtocol::Ss3), drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
}
}
} else if b == 27 && esc + 2 < input.len() as u64 && (input[(esc + 2) as usize] == b'[' || input[(esc + 2) as usize] == b'O') {
// Split off the first ESC once a CSI or SS3 body byte follows, while keeping a bare
// ESC ESC (or a 3-byte tail at timeout) as Alt+Escape. Control strings and recognized
// CSI replies are already intercepted by ti_lead in ti_stream_key.
if esc + 3 >= input.len() as u64 && !final_ {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if esc + 3 < input.len() as u64 && input[(esc + 3) as usize] >= 0x20 && input[(esc + 3) as usize] <= 0x7e {
TiPiece { ev: ti_key(KEY_ESCAPE, 0), n: 1, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else {
TiPiece { ev: ti_key(KEY_ESCAPE, MOD_ALT), n: 2, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
} else {
let mut at: u64 = esc + 1;
let ev: Event = ti_plain(input, &mut at, MOD_ALT, final_, opts);
let after = if at > esc + 1 {
at
} else {
esc
};
let out_ev: Event = match ev {
Event::Unknown(_) => Event::Unknown(ti_span(esc, after)),
other => other,
};
TiPiece { ev: out_ev, n: after - esc, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
}
}
