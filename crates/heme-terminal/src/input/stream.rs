//! `pkg/terminal/input/stream.blood`.
use crate::*;

// --- Streaming input cursor ---
// One cursor owns key, paste and control-string framing. A reply can interrupt a key but never
// paste payload. Only the interrupted key prefix needs storage outside the caller's read buffer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TiPiece {
pub(crate) ev: Event,
pub(crate) n: u64,
pub(crate) drain_csi: bool,
}

pub(crate) fn ti_piece(bytes: &[u8], final_: bool, form: InputForm, trusted_report: bool) -> TiPiece {
let mut n: u64 = 0;
let mut drain_csi: bool = false;
let ev: Event = if bytes.is_empty() {
Event::None
} else if bytes[0] == 27 {
ti_escape(bytes, &mut n, &mut drain_csi, 0, final_, form, trusted_report)
} else {
ti_plain(bytes, &mut n, 0, final_)
};
TiPiece { ev, n, drain_csi }
}

pub(crate) fn ti_key_piece(d: Decoder, tail: &[u8], final_: bool, trusted_report: bool) -> TiPiece {
if d.saved_len == 0 {
ti_piece(tail, final_, d.form, trusted_report)
} else {
let mut scratch: [u8; 257] = [0u8; 257];
let saved: u64 = d.saved_len.min(TI_SAVED_CAP);
let n: u64 = (tail.len() as u64).min(TI_SAVED_MAX - saved);
for i in 0..saved {
scratch[i as usize] = d.saved[i as usize];
}
for i in 0..n {
scratch[(saved + i) as usize] = tail[i as usize];
}
ti_piece(&scratch[..(saved + n) as usize], final_, d.form, trusted_report)
}
}

pub(crate) fn ti_read_paste(input: &[u8], d: &mut Decoder, body: u64, deadline: u64, final_: bool) -> Event {
let ev: Event = ti_paste(input, d, body, final_);
d.mode = if matches!(ev, Event::None) {
InputMode::Paste { body: if d.overflow {
d.at
} else {
body
}, deadline, seen: input.len() as u64 }
} else {
InputMode::Key
};
ev
}

/// Drains parameter/intermediate bytes (`0x20..0x3f`) of an overlong CSI sequence until its
/// final byte (`0x40..0x7e`), a non-CSI interrupting byte (left unread for the next event),
/// `final`, or `deadline`. Advances `d.at` on partial chunks so streaming stays O(1) memory.
pub(crate) fn ti_drain_csi(input: &[u8], d: &mut Decoder, orig_start: u64, scan_from: u64, final_: bool, deadline: u64, now: u64, trusted_report: bool) -> Event {
{
let mut i: u64 = scan_from;
loop {
if i >= input.len() as u64 {
d.at = input.len() as u64;
if final_ {
d.scan = 0;
d.mode = InputMode::Key;
break if input.len() as u64 > orig_start {
Event::Unknown(ti_span(orig_start, input.len() as u64))
} else {
Event::None
};
} else {
d.scan = input.len() as u64;
d.mode = InputMode::CsiDrain(deadline);
break Event::None;
}
}
let b: u8 = input[i as usize];
if b >= 0x20 && b <= 0x3f {
{
i = i + 1;
continue;
};
} else if b >= 0x40 && b <= 0x7e {
d.at = i + 1;
d.scan = 0;
d.mode = InputMode::Key;
break Event::Unknown(ti_span(orig_start, i + 1));
} else {
d.at = i;
d.scan = 0;
d.mode = InputMode::Key;
break if i > orig_start {
Event::Unknown(ti_span(orig_start, i))
} else {
ti_stream_key(input, d, final_, now, trusted_report)
};
}
}
}
}

/// Map logical key offsets (saved prefix plus unread tail) back to live buffer offsets. After
/// compaction an Unknown span can describe only the surviving portion of a malformed key.
pub(crate) fn ti_commit_piece(input: &[u8], d: &mut Decoder, piece: TiPiece, final_: bool, now: u64, trusted_report: bool) -> Event {
let base: u64 = d.at;
let saved: u64 = d.saved_len.min(TI_SAVED_CAP);
let from_tail: u64 = piece.n - saved.min(piece.n);
let remain: u64 = saved - saved.min(piece.n);
for i in 0..remain {
d.saved[i as usize] = d.saved[(piece.n + i) as usize];
}
d.saved_len = remain;
if piece.drain_csi {
d.at = base + from_tail;
return ti_drain_csi(input, d, base, base + from_tail, final_, ti_deadline_add(now, REPLY_TIMEOUT_NS), now, trusted_report);
}
match piece.ev {
Event::Paste(_) => ti_read_paste(input, d, base + from_tail, ti_deadline_add(now, PASTE_TIMEOUT_NS), final_),
Event::Unknown(span) => {
d.at = base + from_tail;
let off: u64 = span.off as u64;
Event::Unknown(ti_span(base + (off - off.min(saved)), d.at))
},
other => {
d.at = base + from_tail;
other
},
}
}

pub(crate) fn ti_deadline_add(now: u64, delta: u64) -> u64 {
tg_sat_add(now, delta)
}

/// Storage capacity of `Decoder.saved` (`[u8; 256]`).
pub(crate) const TI_SAVED_CAP: u64 = 256;

/// Lookahead window for `ti_key_piece` / `ti_stream_key`: one byte past `TI_CSI_MAX` so an
/// overlong CSI triggers `c.fin == 2` and transitions into bounded `CsiDrain`.
pub(crate) const TI_SAVED_MAX: u64 = TI_CSI_MAX + 1;

pub(crate) fn ti_interrupt(input: &[u8], d: &mut Decoder, at: u64, lead: TiLead, now: u64) -> Event {
// A prefix longer than `Decoder.saved` cannot be an interrupted key: leave it unsaved rather
// than overrunning the 256-byte array.
if at > d.at && at - d.at <= TI_SAVED_CAP && d.saved_len <= TI_SAVED_CAP - (at - d.at) {
for i in d.at..at {
d.saved[d.saved_len as usize] = input[i as usize];
d.saved_len = d.saved_len + 1;
}
}
d.at = at;
match lead {
TiLead::String(kind) => {
d.mode = InputMode::String { kind, deadline: ti_deadline_add(now, REPLY_TIMEOUT_NS) };
d.scan = at + ti_reply_prefix(kind).len() as u64;
ti_string(input, d, kind)
},
TiLead::Report { ev, end, resumed } => {
d.at = end;
if resumed {
d.resumed = true;
}
ev
},
_ => Event::None,
}
}

/// Stop at an embedded ESC only if the preceding bytes do not already finish a key. A failed
/// reply prefix goes to the regular grammar unchanged (including Alt+Escape, Alt+] and Alt+P).
pub(crate) fn ti_stream_key(input: &[u8], d: &mut Decoder, final_: bool, now: u64, trusted_report: bool) -> Event {
let start: u64 = d.at;
let room: u64 = TI_SAVED_MAX - d.saved_len.min(TI_SAVED_CAP);
let end: u64 = (input.len() as u64).min(start + room);
{
let mut i: u64 = start;
loop {
let hit: u64 = if i < end && input[i as usize] == 27 {
i
} else {
rt::bytes::find_byte(input, i, end, 27)
};
if hit >= end {
let k: TiPiece = ti_key_piece(*d, &input[start as usize..end as usize], final_, trusted_report);
break if matches!(k.ev, Event::None) {
Event::None
} else {
ti_commit_piece(input, d, k, final_, now, trusted_report)
};
}
let k: TiPiece = ti_key_piece(*d, &input[start as usize..hit as usize], false, trusted_report);
if !matches!(k.ev, Event::None) {
break ti_commit_piece(input, d, k, final_, now, trusted_report);
}
let lead: TiLead = ti_lead(input, hit, final_, d.form, trusted_report);
if matches!(lead, TiLead::Wait) {
break Event::None;
}
if !matches!(lead, TiLead::Key) {
break ti_interrupt(input, d, hit, lead, now);
}
{
i = hit + 1;
continue;
};
}
}
}

/// Pull one event at monotonic `now`. `final` resolves ambiguous key prefixes only. At the
/// separate string deadline discard bytes already scanned, never bytes from the next read.
pub fn decoder_expire(d: &mut Decoder, now: u64) {
match d.mode {
InputMode::String { kind: _, deadline } => if now >= deadline {
let after: u64 = d.scan;
ti_end_string(d, after);
},
InputMode::Paste { body: _, deadline, seen } => if now >= deadline {
ti_end_string(d, seen);
},
InputMode::CsiDrain(deadline) => if now >= deadline {
let after: u64 = d.scan;
ti_end_string(d, after);
},
InputMode::Key => {},
}
}

/// The next event in `input` at time `now`. Plain ASCII and complete non-ASCII UTF-8 scalars
/// return directly without scanning ahead for an interrupting reply or checking Kitty text state.
#[inline]
pub(crate) fn ti_next_event_at(input: &[u8], d: &mut Decoder, final_: bool, now: u64, trusted_report: bool) -> Event {
if d.resumed {
d.resumed = false;
}
if d.text_i < d.text_n {
if d.text_n > TI_TEXT_MAX {
d.text_n = TI_TEXT_MAX;
}
if d.text_i < d.text_n {
let code: u32 = d.text[d.text_i as usize];
d.text_i = d.text_i + 1;
return Event::Key { code, mods: d.text_mods, kind: d.text_kind, key: 0, us_key: None };
}
d.text_i = d.text_n;
}
if matches!(d.mode, InputMode::Key) && d.saved_len == 0 {
let at: u64 = d.at;
if at >= input.len() as u64 {
return Event::None;
}
let b: u8 = input[at as usize];
if b >= 0x20 && b < 0x7f {
d.at = at + 1;
ti_typed(b as u32, 0)
} else if b != 27 && b < 0x80 {
d.at = at + 1;
ti_control(b)
} else if b >= 0x80 {
if b < 0xc2 || b >= 0xf5 {
d.at = at + 1;
Event::Unknown(ti_span(at, at + 1))
} else {
let n: u64 = rt::text::scalar_len(b);
if at + n <= input.len() as u64 {
if let Some(s) = ti_scalar(input, at, n) {
d.at = at + n;
if s >= 0x80 && s <= 0x9f {
return Event::Unknown(ti_span(at, at + n));
}
return ti_typed(s, 0);
}
}
ti_next_input(input, d, final_, now, trusted_report)
}
} else {
ti_next_input(input, d, final_, now, trusted_report)
}
} else {
ti_next_input(input, d, final_, now, trusted_report)
}
}

/// The next event from untrusted wire `input` at time `now`. Host-synthesized `CSI = 48/49 t`
/// resize/resume reports are treated as `Event.Unknown` here; use [[decode_host_report]] or
/// [[Screen.keys_from_host]] for reports produced by [[Host.read]].
#[inline]
pub fn next_event_at(input: &[u8], d: &mut Decoder, final_: bool, now: u64) -> Event {
ti_next_event_at(input, d, final_, now, false)
}

/// No offset the decoder kept from an earlier buffer may index past the one it is handed now: a
/// caller that compacted (or dropped) bytes, or a reply that expired, leaves `at`, `scan` and a
/// paste's body/stall offsets pointing into text that is gone. Clamped, never trapped.
pub(crate) fn ti_clamp(d: &mut Decoder, len: u64) {
let shrunk: bool = d.at > len || d.scan > len;
if d.at > len {
d.at = len;
}
if d.scan > len {
d.scan = len;
}
if d.saved_len > TI_SAVED_CAP {
d.saved_len = TI_SAVED_CAP;
}
if shrunk && matches!(d.mode, InputMode::String { .. }) {
d.overflow = true;
}
if let InputMode::Paste { body, deadline, seen } = d.mode {
d.mode = InputMode::Paste { body: if body > len {
len
} else {
body
}, deadline, seen: if seen > len {
len
} else {
seen
} };
}
}

pub(crate) fn ti_next_input(input: &[u8], d: &mut Decoder, final_: bool, now: u64, trusted_report: bool) -> Event {
ti_clamp(d, input.len() as u64);
decoder_expire(d, now);
let at0: u64 = d.at;
let saved0: u64 = d.saved_len;
let ev: Event = match d.mode {
InputMode::String { kind, deadline: _ } => ti_string(input, d, kind),
InputMode::Paste { body, deadline, seen: _ } => ti_read_paste(input, d, body, deadline, final_),
InputMode::CsiDrain(deadline) => { let orig_start = d.at; let scan_from = d.at; ti_drain_csi(input, d, orig_start, scan_from, final_, deadline, now, trusted_report) },
InputMode::Key => ti_stream_key(input, d, final_, now, trusted_report),
};
ti_form(d, ev);
if let Event::Key { code: _, mods, kind, key: _, us_key: _ } = ev {
if d.saved_len == 0 && d.at > at0 && input[(d.at - 1) as usize] == b'u' {
if saved0 > 0 {
ti_more_text(input, d, at0, saved0, mods, kind);
} else if d.at - at0 >= 6 && input[at0 as usize] == 27 && input[(at0 + 1) as usize] == b'[' {
if ti_has_more_text(input, at0, d.at) {
ti_more_text(input, d, at0, 0, mods, kind);
} else if d.text_n != 0 {
d.text_n = 0;
d.text_i = 0;
}
}
}
}
ev
}

/// Whether `CSI .. u` in `input[from..to]` has a `:` sub-parameter in field 2 (associated text).
#[inline]
pub(crate) fn ti_has_more_text(input: &[u8], from: u64, to: u64) -> bool {
let mut semis: u64 = 0;
for i in (from + 2)..to {
let b: u8 = input[i as usize];
if b == 59 {
semis = semis + 1;
} else if b == 58 && semis == 2 {
return true;
}
}
false
}

/// Queues the scalars after the first in the text field of the Kitty key just read: the token is
/// the decoder's saved prefix (`saved0` bytes, still in place, since the key took all of it) and
/// then `input[at0..d.at]`, at most `TI_CSI_MAX` bytes.
pub(crate) fn ti_more_text(input: &[u8], d: &mut Decoder, at0: u64, saved0: u64, mods: u8, kind: u8) {
let saved: u64 = saved0.min(TI_SAVED_CAP);
let n: u64 = saved + (d.at - at0);
if d.text_n != 0 {
d.text_n = 0;
d.text_i = 0;
}
d.text_mods = mods;
d.text_kind = kind;
{
let (mut i, mut field, mut sub, mut cur): (u64, u64, u64, u64) = (0, 0, 0, 0);
loop {
if i >= n || field > 2 {
break;
}
let b: u8 = if i < saved {
d.saved[i as usize]
} else {
input[(at0 + i - saved) as usize]
};
if b >= b'0' && b <= b'9' {
{
(i, cur) = (i + 1, if cur > 0x10ffff {
cur
} else {
cur * 10 + (b - 48) as u64
});
continue;
};
} else if b == b';' || b == b':' || b == b'u' {
if field == 2 && sub > 0 && ti_is_text_scalar(cur) && d.text_n < TI_TEXT_MAX {
d.text[d.text_n as usize] = cur as u32;
d.text_n = d.text_n + 1;
}
if b == b';' {
{
(i, field, sub, cur) = (i + 1, field + 1, 0, 0);
continue;
};
} else if b == b':' {
{
(i, sub, cur) = (i + 1, sub + 1, 0);
continue;
};
} else {
break;
}
} else {
{
i = i + 1;
continue;
};
}
}
}
}

/// What the stream says about the reports after it, each in order with the reports around it: the
/// terminal's report of DEC mode 1016 switches mouse reports to pixels or back, a size report with
/// pixels gives the cell's size, and its Kitty flags say whether keys carry their US place.
pub(crate) fn ti_form(d: &mut Decoder, ev: Event) {
match ev {
Event::Mode { mode, value } => if mode == 1016 {
d.form.pixels = value == 1 || value == 3;
},
Event::KittyFlags(flags) => {
d.form.kitty_active = (flags & 1) != 0;
d.form.us_keys = (flags & 4) != 0;
},
Event::DeviceAttrs => {
d.form.expect_cpr = false;
},
Event::Mouse { kind, button, col: _, row: _, mods: _, sub_x: _, sub_y: _ } => {
if button < 3 {
let bit: u8 = (1u8 << button);
if kind == MOUSE_PRESS {
d.form.held_buttons = d.form.held_buttons | bit;
} else if kind == MOUSE_RELEASE {
d.form.held_buttons = d.form.held_buttons & (255 ^ bit);
}
}
},
Event::Resize { cols, rows, width, height, inband } => if cols > 0 && rows > 0 {
if width >= cols && height >= rows {
d.form.w = width / cols;
d.form.h = height / rows;
d.pixels_source = if inband {
2
} else {
1
};
} else if inband || d.pixels_source == 1 {
d.form.w = 0;
d.form.h = 0;
d.pixels_source = 0;
}
},
_ => {},
}
}

/// The single wakeup the decoder needs. Partial key ambiguity restarts on input; a committed
/// reply's absolute expiry never moves. Paste payload has no ESC timeout.
pub fn decoder_deadline(d: Decoder, len: u64, final_: bool, now: u64) -> u64 {
match d.mode {
InputMode::String { kind: _, deadline } => deadline,
InputMode::Paste { body: _, deadline, seen: _ } => deadline,
InputMode::CsiDrain(deadline) => deadline,
InputMode::Key => if !final_ && (d.at < len || d.saved_len > 0) {
ti_deadline_add(now, ESC_TIMEOUT_NS)
} else {
0
},
}
}

/// Adds monotonic `now` to a relative deadline stored while running `next_event_at` at `now = 0`.
pub(crate) fn ti_rebase_deadline(d: &mut Decoder, now: u64) {
d.mode = match d.mode {
InputMode::String { kind, deadline } => InputMode::String { kind, deadline: ti_deadline_add(now, deadline) },
InputMode::Paste { body, deadline, seen } => InputMode::Paste { body, deadline: ti_deadline_add(now, deadline), seen },
InputMode::CsiDrain(deadline) => InputMode::CsiDrain(ti_deadline_add(now, deadline)),
InputMode::Key => InputMode::Key,
};
}

#[inline]
pub fn next_event(input: &[u8], d: &mut Decoder, final_: bool) -> Event {
if matches!(d.mode, InputMode::Key) {
let ev: Event = next_event_at(input, d, final_, 0);
if !matches!(d.mode, InputMode::Key) {
ti_rebase_deadline(d, now_ns());
}
ev
} else {
next_event_at(input, d, final_, now_ns())
}
}

// --- Clock-free InputStream ---
// Clock-free input framing for an application-owned event loop. Append to the same
// buffer until drained; compact with compact_input before reading more bytes.
/// Earlier of two monotonic deadlines, where `0` means no deadline (wait forever).
pub(crate) fn cap_deadline(a: u64, b: u64) -> u64 {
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

#[derive(Clone, Copy, Debug)]
pub struct InputStream {
pub cursor: Decoder,
pub observed: u64,
pub deadline: u64,
}

pub fn input_stream() -> InputStream {
InputStream { cursor: decoder(), observed: 0, deadline: 0 }
}

impl InputStream {
/// Caps an event loop's poll deadline (`0` = wait forever) to any pending escape/reply/paste
/// deadline so a lone `Esc` flushes promptly within `ESC_TIMEOUT_NS` (25 ms).
pub fn wait_deadline(self, deadline: u64) -> u64 {
cap_deadline(deadline, self.deadline)
}
}

pub(crate) fn ti_mode_tag(m: InputMode) -> u8 {
match m {
InputMode::Key => 0,
InputMode::Paste { body: _, deadline: _, seen: _ } => 1,
InputMode::String { kind: _, deadline: _ } => 2,
InputMode::CsiDrain(_) => 3,
}
}

pub(crate) fn ti_mode_deadline(m: InputMode) -> u64 {
match m {
InputMode::Key => 0,
InputMode::Paste { body: _, deadline, seen: _ } => deadline,
InputMode::String { kind: _, deadline } => deadline,
InputMode::CsiDrain(deadline) => deadline,
}
}

/// Whether `bytes` begins with a complete host-synthesized resize (`CSI = 48 ; ... t`) or resume
/// (`CSI = 49 ; ... t`) report. `ti_decode_step` only runs this pre-report flush when the caller
/// passes `trusted_report = true` (from [[Host.last_read_was_report]]): `Host` only emits one
/// once no escape prefix, control string, paste, or CSI drain is open, so we expire any open non-Key mode and
/// flush any previously observed escape prefix (or saved key) first regardless of clock skew,
/// while raw terminal bytes carrying the same escape remain untrusted wire payload.
pub(crate) fn ti_starts_host_report(bytes: &[u8]) -> bool {
if bytes.len() < 6 || bytes[0] != 27 || bytes[1] != b'[' || bytes[2] != b'=' {
return false;
}
let c: TiCsi = ti_parse_csi(bytes, 2);
c.marker == 61 && c.inter == 0 && c.fin == b't' && (c.p0 == 48 || c.p0 == 49)
}

/// Whether `ti_stream_key` on `prev` (`d.mode is InputMode.Key`) stalls on a `TiLead.Wait`
/// prefix that commits to `TiLead.String` when `final = true` (e.g. `ESC ] 1`, `ESC P 1`).
/// Reused directly by `Host` so `Host` and the decoder anchor the promoted
/// `REPLY_TIMEOUT_NS` window to the prefix deadline even when the 25 ms tick is skipped.
pub(crate) fn ti_has_promotable_str(d: Decoder, prev: &[u8]) -> bool {
if !matches!(d.mode, InputMode::Key) || d.text_i < d.text_n || d.at >= prev.len() as u64 {
return false;
}
let start: u64 = d.at;
let room: u64 = TI_SAVED_MAX - d.saved_len.min(TI_SAVED_CAP);
let end: u64 = (prev.len() as u64).min(start + room);
{
let mut i: u64 = start;
loop {
let hit: u64 = if i < end && prev[i as usize] == 27 {
i
} else {
rt::bytes::find_byte(prev, i, end, 27)
};
if hit >= end {
break false;
}
let k: TiPiece = ti_key_piece(d, &prev[start as usize..hit as usize], false, false);
if !matches!(k.ev, Event::None) {
break false;
}
match ti_lead(prev, hit, false, d.form, false) {
TiLead::Wait => break matches!(ti_lead(prev, hit, true, d.form, false), TiLead::String(_)),
TiLead::Key => {
i = hit + 1;
continue;
},
_ => break false,
}
}
}
}

pub(crate) fn ti_compact_stream(d: &mut Decoder, buf: &mut Bytes, observed: &mut u64) {
let before: u64 = buf.len() as u64;
decoder_compact(d, buf);
let after: u64 = buf.len() as u64;
let dropped: u64 = if before > after {
before - after
} else {
0
};
*observed = if *observed > dropped {
(*observed - dropped).min(after)
} else {
0
};
}

/// Expires any open non-`Key` mode (`String`, `Paste`, or `CsiDrain`) up to `observed`, returning
/// its stored deadline (or `0` when already in `InputMode.Key`). Mirrors [[decoder_expire]] for
/// trusted host reports where `Host` already waited for the open frame to finish or time out.
pub(crate) fn ti_expire_open_mode(d: &mut Decoder, observed: u64) -> u64 {
match d.mode {
InputMode::String { kind: _, deadline } => {
{ let at = d.scan.min(observed); ti_end_string(d, at) };
deadline
},
InputMode::Paste { body: _, deadline, seen } => {
ti_end_string(d, seen.min(observed));
deadline
},
InputMode::CsiDrain(deadline) => {
{ let at = d.scan.min(observed); ti_end_string(d, at) };
deadline
},
InputMode::Key => 0,
}
}

pub(crate) fn ti_decode_step(bytes: &[u8], d: &mut Decoder, observed: &mut u64, deadline: &mut u64, now: u64, trusted_report: bool) -> Event {
let unchanged: bool = *observed == bytes.len() as u64;
if d.text_i < d.text_n {
let prev = &bytes[..(*observed).min(bytes.len() as u64) as usize];
let ev: Event = next_event_at(prev, d, false, now);
if !matches!(ev, Event::None) {
return ev;
}
}
if trusted_report && *observed < bytes.len() as u64 && d.text_i >= d.text_n && (d.at < *observed || d.saved_len > 0 || !matches!(d.mode, InputMode::Key)) && ti_starts_host_report(&bytes[*observed as usize..bytes.len()]) {
let prev = &bytes[..*observed as usize];
let ev_pre: Event = {
let (mut step, mut key_due, mut expired_str): (u8, u64, bool) = (0, *deadline, false);
loop {
if step >= 2 || (d.at >= *observed && d.saved_len == 0 && matches!(d.mode, InputMode::Key)) {
break Event::None;
}
if !matches!(d.mode, InputMode::Key) {
let mode_due: u64 = ti_expire_open_mode(d, *observed);
{
(step, key_due, expired_str) = (step + 1, mode_due, true);
continue;
};
}
if !matches!(d.mode, InputMode::Key) {
break Event::None;
}
let esc_prefix: bool = (d.saved_len > 0 && d.saved[0] == 27) || (d.at < *observed && rt::bytes::find_byte(prev, d.at, *observed, 27) < *observed);
if !expired_str && !esc_prefix && (key_due == 0 || now < key_due) {
break Event::None;
}
let flush_now: u64 = if key_due != 0 && now >= key_due {
key_due
} else {
now
};
let mode_before: u8 = ti_mode_tag(d.mode);
let due_before: u64 = ti_mode_deadline(d.mode);
let first: Event = next_event_at(prev, d, false, flush_now);
let mode_changed: bool = ti_mode_tag(d.mode) != mode_before || ti_mode_deadline(d.mode) != due_before;
let ev: Event = if matches!(first, Event::None) && !mode_changed {
next_event_at(prev, d, true, flush_now)
} else {
first
};
if !matches!(ev, Event::None) {
break ev;
}
if !matches!(d.mode, InputMode::Key) {
let mode_due: u64 = ti_expire_open_mode(d, *observed);
{
(step, key_due, expired_str) = (step + 1, mode_due, true);
continue;
};
}
break Event::None;
}
};
if !matches!(ev_pre, Event::None) {
if d.at < *observed || d.saved_len > 0 || d.text_i < d.text_n {
return ev_pre;
}
*deadline = decoder_deadline(*d, bytes.len() as u64, false, now);
*observed = bytes.len() as u64;
return ev_pre;
}
}
let expired: bool = unchanged && *deadline != 0 && now >= *deadline;
let mode_before: u8 = ti_mode_tag(d.mode);
let due_before: u64 = ti_mode_deadline(d.mode);
let obs: u64 = (*observed).min(bytes.len() as u64);
if matches!(d.mode, InputMode::Key) && *deadline != 0 && now >= *deadline && ti_has_promotable_str(*d, &bytes[..obs as usize]) {
let _ = next_event_at(&bytes[..obs as usize], d, true, *deadline);
}
let first: Event = ti_next_event_at(bytes, d, false, now, trusted_report);
let mode_changed: bool = ti_mode_tag(d.mode) != mode_before || ti_mode_deadline(d.mode) != due_before;
let flushed: bool = expired && matches!(first, Event::None) && !mode_changed;
let ev: Event = if flushed {
ti_next_event_at(bytes, d, true, now, trusted_report)
} else {
first
};
let done: bool = flushed && matches!(ev, Event::None);
if !matches!(ev, Event::None) || !unchanged || *deadline == 0 || expired || mode_changed {
*deadline = decoder_deadline(*d, bytes.len() as u64, done, now);
}
*observed = bytes.len() as u64;
ev
}

/// Decodes the next event from raw terminal `bytes` at monotonic `now`. For a chunk where
/// [[Host.last_read_was_report]] is `true`, call [[decode_host_report]] while draining that
/// chunk (before appending any subsequent raw bytes).
pub fn decode(s: &mut InputStream, bytes: &[u8], now: u64) -> Event {
ti_decode_step(bytes, &mut s.cursor, &mut s.observed, &mut s.deadline, now, false)
}

/// Same as [[decode]] when the newly appended bytes in `bytes` begin with a host-synthesized
/// resize or resume report ([[Host.last_read_was_report]] returned `true`), flushing any open
/// control string, bracketed paste, CSI drain, or incomplete escape prefix before it despite Host/decoder clock skew.
pub fn decode_host_report(s: &mut InputStream, bytes: &[u8], now: u64) -> Event {
ti_decode_step(bytes, &mut s.cursor, &mut s.observed, &mut s.deadline, now, true)
}

/// Applies a host-queried window size (for example `Host.size()` after `WakeChannel.wait_host`
/// returns `WAIT_RESIZE`) to the decoder's cached cell-pixel geometry using the same
/// `inband = false` rules as a synthetic `CSI = 48 t` report, returning the clamped
/// `Event.Resize` for `Modes.hear`.
pub fn note_host_resize(s: &mut InputStream, ws: Winsize) -> Event {
let ev: Event = ti_resize_event(ws.ws_col as u64, ws.ws_row as u64, ws.ws_xpixel as u64, ws.ws_ypixel as u64, false);
ti_form(&mut s.cursor, ev);
ev
}

pub fn compact_input(s: &mut InputStream, buf: &mut Bytes) {
ti_compact_stream(&mut s.cursor, buf, &mut s.observed);
}
