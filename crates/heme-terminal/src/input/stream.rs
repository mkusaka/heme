//! `pkg/terminal/input/stream.blood`.
use crate::*;

// --- Streaming input cursor ---
// One cursor owns key, paste and control-string framing. A reply can interrupt a key but never
// paste payload (trusted host reports during streaming paste are delivered out of band while
// keeping any partial `CSI 201 ~` prefix live in the caller's buffer). Only an interrupted key
// prefix needs storage outside the caller's read buffer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TiPiece {
pub(crate) ev: Event,
pub(crate) n: u64,
pub(crate) proto: Option<RawProtocol>,
pub(crate) drain_proto: Option<RawProtocol>,
pub(crate) is_cpr: bool,
/// Logical field-2 bounds inside the parsed slice for Kitty `CSI .. u` keys (`0, 0` when absent).
pub(crate) kitty_text_off: u64,
pub(crate) kitty_text_end: u64,
pub(crate) kitty_more_text: bool,
}

pub(crate) fn ti_piece(bytes: &[u8], final_: bool, form: InputForm, trusted_report: bool, opts: Options) -> TiPiece {
if bytes.is_empty() {
TiPiece { ev: Event::None, n: 0, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
} else if bytes[0] == 27 {
ti_escape(bytes, 0, final_, form, trusted_report, opts)
} else {
let mut n: u64 = 0;
let ev = ti_plain(bytes, &mut n, 0, final_, opts);
TiPiece { ev, n, proto: None, drain_proto: None, is_cpr: false, kitty_text_off: 0, kitty_text_end: 0, kitty_more_text: false }
}
}

pub(crate) fn ti_key_piece(d: Decoder, tail: &[u8], final_: bool, trusted_report: bool) -> TiPiece {
if d.saved_len == 0 {
ti_piece(tail, final_, d.form, trusted_report, d.options)
} else {
let mut scratch: [u8; 257] = [0u8; 257];
let saved = d.saved_len.min(TI_SAVED_CAP);
let n = (tail.len() as u64).min(TI_SAVED_MAX - saved);
for i in 0..saved {
scratch[i as usize] = d.saved[i as usize];
}
for i in 0..n {
scratch[(saved + i) as usize] = tail[i as usize];
}
ti_piece(&scratch[..(saved + n) as usize], final_, d.form, trusted_report, d.options)
}
}

pub(crate) fn ti_clear_paste_state(d: &mut Decoder) {
d.paste_streaming = false;
d.paste_started = false;
d.paste_seg_n = 0;
d.paste_seg_len = 0;
d.paste_resume_at = 0;
d.paste_seg_flushing = false;
}

pub(crate) fn ti_read_paste(input: &[u8], d: &mut Decoder, body: u64, deadline: u64, now: u64, end_mode: TiStreamEnd) -> Event {
let was_open = matches!(d.mode, InputMode::Paste { .. });
if !was_open {
ti_clear_paste_state(d);
d.scan = body;
d.overflow = false;
d.paste_streaming = d.options.streaming_paste;
}
if d.paste_streaming {
let ev = ti_paste(input, d, body, end_mode);
if matches!(ev, Event::Paste(_)) {
if (d.paste_flags & PASTE_END) != 0 {
d.mode = InputMode::Key;
ti_clear_paste_state(d);
} else {
d.mode = InputMode::Paste { body: d.at, deadline: 0, seen: input.len() as u64 };
}
} else if matches!(ev, Event::None) {
let cont = if was_open {
body
} else {
if d.at > body {
d.at
} else {
body
}
};
d.mode = InputMode::Paste { body: cont, deadline: 0, seen: input.len() as u64 };
} else {
d.mode = InputMode::Key;
ti_clear_paste_state(d);
}
ev
} else {
let ev = ti_paste(input, d, body, end_mode);
let eff_deadline = if deadline == 0 {
ti_deadline_add(now, PASTE_TIMEOUT_NS)
} else {
deadline
};
d.mode = if matches!(ev, Event::None) {
InputMode::Paste { body: if d.overflow {
d.at
} else {
body
}, deadline: eff_deadline, seen: input.len() as u64 }
} else {
InputMode::Key
};
ev
}
}

/// Drains parameter/intermediate bytes (`0x20..0x3f`) of an overlong CSI or SS3 sequence until its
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
let proto = d.drain_proto;
d.drain_proto = None;
if input.len() as u64 > orig_start {
let span = ti_span(orig_start, input.len() as u64);
ti_set_meta(d, span, proto, false, ti_span(0, 0));
d.last_overflow = true;
break Event::Unknown(span);
} else {
break Event::None;
}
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
let proto = d.drain_proto;
d.drain_proto = None;
let span = ti_span(orig_start, i + 1);
ti_set_meta(d, span, proto, false, ti_span(0, 0));
d.last_overflow = true;
break Event::Unknown(span);
} else {
d.at = i;
d.scan = 0;
d.mode = InputMode::Key;
let proto = d.drain_proto;
d.drain_proto = None;
if i > orig_start {
let span = ti_span(orig_start, i);
ti_set_meta(d, span, proto, false, ti_span(0, 0));
d.last_overflow = true;
break Event::Unknown(span);
} else {
if d.at > TI_SPAN_MAX - TI_CSI_MAX {
break Event::None;
}
break ti_stream_key(input, d, final_, now, trusted_report);
}
}
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TiTextQueue {
AfterFirst,
All,
}

/// Queues scalars from the Kitty associated-text field `logical[from..to]`, where `logical` is
/// `d.saved[0..saved]` concatenated with `input[base..]`.
pub(crate) fn ti_queue_kitty_text(input: &[u8], d: &mut Decoder, base: u64, saved: u64, from: u64, to: u64, mods: u8, kind: u8, which: TiTextQueue) {
let sn = saved.min(TI_SAVED_CAP);
let avail = if input.len() as u64 > base {
input.len() as u64 - base
} else {
0
};
let limit = to.min(sn + avail);
if d.text_n != 0 {
d.text_n = 0;
d.text_i = 0;
}
d.text_mods = mods;
d.text_kind = kind;
if from >= limit {
return;
}
let mut sub: u64 = 0;
let mut cur: u64 = 0;
for i in from..limit {
let b = if i < sn {
d.saved[i as usize]
} else {
input[(base + i - sn) as usize]
};
if b >= b'0' && b <= b'9' {
cur = if cur > 0x10ffff {
cur
} else {
cur * 10 + (b - 48) as u64
};
} else if b == b':' {
let take = match which {
TiTextQueue::AfterFirst => sub > 0,
TiTextQueue::All => true,
};
if take && ti_is_text_scalar(cur) && d.text_n < TI_TEXT_MAX {
d.text[d.text_n as usize] = cur as u32;
d.text_n += 1;
}
sub += 1;
cur = 0;
} else {
return;
}
}
let take = match which {
TiTextQueue::AfterFirst => sub > 0,
TiTextQueue::All => true,
};
if take && ti_is_text_scalar(cur) && d.text_n < TI_TEXT_MAX {
d.text[d.text_n as usize] = cur as u32;
d.text_n += 1;
}
}

/// Map logical key offsets (saved prefix plus unread tail) back to live buffer offsets and record
/// event metadata directly from `piece`. After compaction an Unknown span describes only the
/// surviving portion of a malformed key.
pub(crate) fn ti_commit_piece(input: &[u8], d: &mut Decoder, piece: TiPiece, final_: bool, now: u64, trusted_report: bool) -> Event {
let base: u64 = d.at;
let saved: u64 = d.saved_len.min(TI_SAVED_CAP);
let from_tail: u64 = piece.n - saved.min(piece.n);
let remain: u64 = saved - saved.min(piece.n);
let mut last_text = ti_span(0, 0);
if let Event::Key { code: _, mods, kind, key: _, us_key: _ } = piece.ev && remain == 0 && piece.kitty_text_end > piece.kitty_text_off {
let text_split = piece.kitty_text_off < saved;
if d.options.preserve_kitty_code {
if text_split {
// Mid-text-field interruption cannot be represented as one contiguous input Span;
// queue all associated text scalars while `d.saved[0..saved]` is still live.
ti_queue_kitty_text(input, d, base, saved, piece.kitty_text_off, piece.kitty_text_end, mods, kind, TiTextQueue::All);
} else {
last_text = ti_span(base + (piece.kitty_text_off - saved), base + (piece.kitty_text_end - saved));
}
} else if piece.kitty_more_text {
ti_queue_kitty_text(input, d, base, saved, piece.kitty_text_off, piece.kitty_text_end, mods, kind, TiTextQueue::AfterFirst);
} else if d.text_n != 0 {
d.text_n = 0;
d.text_i = 0;
}
}
for i in 0..remain {
d.saved[i as usize] = d.saved[(piece.n + i) as usize];
}
d.saved_len = remain;
if let Some(dp) = piece.drain_proto {
d.at = base + from_tail;
d.drain_proto = Some(dp);
d.discarded_count += 1;
return ti_drain_csi(input, d, base, base + from_tail, final_, ti_deadline_add(now, REPLY_TIMEOUT_NS), now, trusted_report);
}
match piece.ev {
Event::Paste(_) => ti_read_paste(input, d, base + from_tail, ti_deadline_add(now, PASTE_TIMEOUT_NS), now, if final_ {
TiStreamEnd::Final
} else {
TiStreamEnd::More
}),
Event::Unknown(span) => {
d.at = base + from_tail;
let off: u64 = span.off as u64;
let live_span = ti_span(base + (off - off.min(saved)), d.at);
ti_set_meta(d, live_span, piece.proto, piece.is_cpr, ti_span(0, 0));
Event::Unknown(live_span)
},
other => {
d.at = base + from_tail;
{ let span = ti_span(base, d.at); ti_set_meta(d, span, piece.proto, false, last_text) };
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

/// Saves `input[d.at..at]` into `d.saved` when it fits without overrunning the 256-byte buffer.
pub(crate) fn ti_save_prefix(input: &[u8], d: &mut Decoder, at: u64) {
if at > d.at && at - d.at <= TI_SAVED_CAP && d.saved_len <= TI_SAVED_CAP - (at - d.at) {
for i in d.at..at {
d.saved[d.saved_len as usize] = input[i as usize];
d.saved_len += 1;
}
}
}

/// Saves any interrupted key prefix before `at` and enters `InputMode.String` for `kind` anchored
/// at `now`, resetting `d.string_ready`.
pub(crate) fn ti_enter_string(input: &[u8], d: &mut Decoder, at: u64, kind: ReplyKind, now: u64) {
ti_save_prefix(input, d, at);
d.at = at;
d.mode = InputMode::String { kind, deadline: ti_deadline_add(now, REPLY_TIMEOUT_NS) };
d.scan = at + ti_reply_prefix(kind).len() as u64;
d.string_ready = false;
}

pub(crate) fn ti_interrupt(input: &[u8], d: &mut Decoder, at: u64, lead: TiLead, now: u64) -> Event {
match lead {
TiLead::String(kind) => {
ti_enter_string(input, d, at, kind, now);
ti_string(input, d, kind)
},
TiLead::Report { ev, end, proto, is_cpr, resumed } => {
ti_save_prefix(input, d, at);
d.at = end;
if resumed {
d.resumed = true;
}
ti_set_meta(d, ti_span(at, end), proto, is_cpr, ti_span(0, 0));
ev
},
_ => {
ti_save_prefix(input, d, at);
d.at = at;
Event::None
},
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
let lead: TiLead = ti_lead(input, hit, final_, d.form, trusted_report, d.options);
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

/// Expires any active `InputMode.String`, `InputMode.Paste`, or `InputMode.CsiDrain` whose nonzero
/// `deadline <= now` by discarding bytes already scanned (`d.scan` or `seen`, never bytes from a
/// later read) and returning to `InputMode.Key`. Streaming pastes (`deadline == 0`) never expire,
/// and an `InputMode.String` with an already-latched terminator (`string_ready`) is not expired
/// until decoded.
pub fn decoder_expire(d: &mut Decoder, now: u64) {
match d.mode {
InputMode::String { kind: _, deadline } => if !d.string_ready && deadline != 0 && now >= deadline {
let after = d.scan;
ti_end_string(d, after);
},
InputMode::Paste { body: _, deadline, seen } => if deadline != 0 && now >= deadline {
ti_end_string(d, seen);
},
InputMode::CsiDrain(deadline) => if deadline != 0 && now >= deadline {
let after = d.scan;
ti_end_string(d, after);
},
InputMode::Key => {},
}
}

/// Whether `d.at` is too close to or past `TI_SPAN_MAX` to emit a representable `std.bytes.Span`
/// (including up to `TI_CSI_MAX` bytes for a Key/Kitty text span), requiring compaction first.
#[inline]
pub(crate) fn ti_at_needs_compact(d: Decoder) -> bool {
d.at > TI_SPAN_MAX || (matches!(d.mode, InputMode::Key) && d.at > TI_SPAN_MAX - TI_CSI_MAX) || (d.paste_seg_n > 0 && d.paste_resume_at > TI_SPAN_MAX) || d.report_needs_compact
}

/// The next event in `input` at time `now`. Plain ASCII and complete non-ASCII UTF-8 scalars
/// return directly without scanning ahead for an interrupting reply or checking Kitty text state.
#[inline]
pub(crate) fn ti_next_event_at(input: &[u8], d: &mut Decoder, final_: bool, now: u64, trusted_report: bool) -> Event {
if d.resumed {
d.resumed = false;
}
if d.text_n > TI_TEXT_MAX {
d.text_n = TI_TEXT_MAX;
}
if d.text_i > d.text_n {
d.text_i = d.text_n;
}
if d.text_i < d.text_n {
let code: u32 = d.text[d.text_i as usize];
d.text_i += 1;
return Event::Key { code, mods: d.text_mods, kind: d.text_kind, key: 0, us_key: None };
}
if !matches!(d.mode, InputMode::Key) {
ti_clamp(d, input.len() as u64);
decoder_expire(d, now);
} else if d.at > input.len() as u64 || d.scan > input.len() as u64 || d.saved_len > TI_SAVED_CAP || d.paste_seg_n > 0 || d.paste_streaming || d.string_ready {
ti_clamp(d, input.len() as u64);
}
if ti_at_needs_compact(*d) {
return Event::None;
}
if d.deferred_etx {
d.deferred_etx = false;
if d.at < input.len() as u64 && input[d.at as usize] == 3 {
let etx_at = d.at;
if !matches!(d.mode, InputMode::Key) {
ti_end_string(d, etx_at + 1);
} else {
d.at = etx_at + 1;
}
ti_set_meta(d, ti_span(etx_at, etx_at + 1), None, false, ti_span(0, 0));
return ti_control(3);
}
}
if matches!(d.mode, InputMode::Key) && d.saved_len == 0 {
let at: u64 = d.at;
if at >= input.len() as u64 {
return Event::None;
}
let b: u8 = input[at as usize];
if b >= 0x20 && b < 0x7f {
d.at = at + 1;
ti_set_meta(d, ti_span(at, at + 1), None, false, ti_span(0, 0));
ti_typed(b as u32, 0)
} else if b != 27 && b < 0x80 {
d.at = at + 1;
ti_set_meta(d, ti_span(at, at + 1), None, false, ti_span(0, 0));
ti_control(b)
} else if b >= 0x80 {
if d.options.eight_bit_meta {
ti_next_input(input, d, final_, now, trusted_report)
} else if b < 0xc2 || b >= 0xf5 {
d.at = at + 1;
let span = ti_span(at, at + 1);
ti_set_meta(d, span, None, false, ti_span(0, 0));
Event::Unknown(span)
} else {
let n: u64 = rt::text::scalar_len(b);
if at + n <= input.len() as u64 {
if let Some(s) = ti_scalar(input, at, n) {
d.at = at + n;
let span = ti_span(at, at + n);
ti_set_meta(d, span, None, false, ti_span(0, 0));
if s >= 0x80 && s <= 0x9f {
return Event::Unknown(span);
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
if !matches!(d.mode, InputMode::Paste { .. }) {
ti_clear_paste_state(d);
} else {
if d.paste_seg_n > 5 {
d.paste_seg_n = 5;
}
if d.paste_seg_n > 0 {
let mut total_held: u64 = 0;
for i in 0..d.paste_seg_n as u64 {
if d.paste_seg_off[i as usize] > len {
d.paste_seg_off[i as usize] = len;
}
if d.paste_seg_end[i as usize] > len {
d.paste_seg_end[i as usize] = len;
}
if d.paste_seg_end[i as usize] < d.paste_seg_off[i as usize] {
d.paste_seg_end[i as usize] = d.paste_seg_off[i as usize];
}
total_held += d.paste_seg_end[i as usize] - d.paste_seg_off[i as usize];
}
d.paste_seg_len = total_held.min(5) as u8;
if d.paste_resume_at > len {
d.paste_resume_at = len;
}
}
}
if d.scan >= len || !matches!(d.mode, InputMode::String { .. }) {
d.string_ready = false;
}
if shrunk && matches!(d.mode, InputMode::String { .. }) {
ti_discard_over(d);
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
let ev: Event = match d.mode {
InputMode::String { kind, deadline: _ } => ti_string(input, d, kind),
InputMode::Paste { body, deadline, seen: _ } => ti_read_paste(input, d, body, deadline, now, if final_ {
TiStreamEnd::Final
} else {
TiStreamEnd::More
}),
InputMode::CsiDrain(deadline) => { let orig_start = d.at; let scan_from = d.at; ti_drain_csi(input, d, orig_start, scan_from, final_, deadline, now, trusted_report) },
InputMode::Key => ti_stream_key(input, d, final_, now, trusted_report),
};
ti_form(d, ev);
ev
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
let bit: u8 = 1u8 << button;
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
let wait = if d.options.esc_timeout_ns == 0 {
1
} else {
d.options.esc_timeout_ns
};
ti_deadline_add(now, wait)
} else {
0
},
}
}

/// Adds monotonic `now` to a relative deadline stored while running `next_event_at` at `now = 0`,
/// preserving `0` ("no deadline", such as an open streaming paste).
pub(crate) fn ti_rebase_deadline(d: &mut Decoder, now: u64) {
d.mode = match d.mode {
InputMode::String { kind, deadline } => InputMode::String { kind, deadline: if deadline == 0 {
0
} else {
ti_deadline_add(now, deadline)
} },
InputMode::Paste { body, deadline, seen } => InputMode::Paste { body, deadline: if deadline == 0 {
0
} else {
ti_deadline_add(now, deadline)
}, seen },
InputMode::CsiDrain(deadline) => InputMode::CsiDrain(if deadline == 0 {
0
} else {
ti_deadline_add(now, deadline)
}),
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
/// A fresh clock-free input stream configured with `options`.
pub fn with_options(options: Options) -> InputStream {
InputStream { cursor: Decoder::with_options(options), observed: 0, deadline: 0 }
}
}

impl InputStream {
/// Drops pending input in the stream cursor and resets its observed clock/deadline state.
///
/// Follows [[Decoder.reset]]'s buffer-retention contract:
/// - `ResetMode.ClearAll`: resets `cursor`, `observed`, and `deadline`; the caller must discard
///   the entire buffered pending frame (including any intervening already-delivered host reports
///   following held streaming-paste fragments).
/// - `ResetMode.KeepPendingReply`: preserves an unfinished `InputMode.String` or
///   `InputMode.CsiDrain` along with `observed` and its active `deadline`, so the caller must
///   keep `0..s.cursor.at` and unread reply bytes intact (or rebase via `compact_input`) until
///   the reply completes or expires (any subsequent `decode_host_report` still finds the prior
///   buffer boundary). In `InputMode.Key` and `InputMode.Paste`, resets to `.Key` with
///   `observed = 0` and `deadline = 0`; inspect `s.cursor.mode is .Key` to determine whether to
///   discard or retain the buffer.
pub fn reset(&mut self, mode: ResetMode) {
self.cursor.reset(mode);
if matches!(mode, ResetMode::KeepPendingReply) && !matches!(self.cursor.mode, InputMode::Key) {
self.deadline = decoder_deadline(self.cursor, 0, false, 0);
} else {
self.observed = 0;
self.deadline = 0;
}
}
}

impl InputStream {
/// Caps an event loop's poll deadline (`0` = wait forever) to any pending escape/reply/paste
/// deadline so a lone `Esc` flushes promptly within `Decoder.Options.esc_timeout_ns` (default 25 ms).
pub fn wait_deadline(self, deadline: u64) -> u64 {
cap_deadline(deadline, self.deadline)
}
}

pub(crate) fn ti_mode_tag(m: InputMode) -> u8 {
match m {
InputMode::Key => 0,
InputMode::Paste { .. } => 1,
InputMode::String { .. } => 2,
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
/// (`CSI = 49 ; ... t`) report. `ti_decode_step` only runs this trusted-report path when the
/// caller passes `trusted_report = true` (from [[Host.last_read_was_report]]): for control
/// strings, bounded pastes, CSI drains, or incomplete key prefixes we expire/flush first
/// regardless of clock skew, while an open streaming paste (`Decoder.Options.streaming_paste`) is
/// preserved and the trusted report is delivered out of band. Raw terminal bytes carrying the
/// same escape remain untrusted wire payload.
pub(crate) fn ti_starts_host_report(bytes: &[u8]) -> bool {
if bytes.len() < 6 || bytes[0] != 27 || bytes[1] != b'[' || bytes[2] != b'=' {
return false;
}
let c: TiCsi = ti_parse_csi(bytes, 2);
c.marker == 61 && c.inter == 0 && c.fin == b't' && (c.p0 == 48 || c.p0 == 49)
}

/// Scans `input[d.at..]` (up to `TI_SAVED_MAX`) for the first embedded `ESC` whose non-`Key`
/// `ti_lead` interrupts an incomplete key prefix; returns `.None` if no such `ESC` exists or an
/// earlier key completes before it.
pub(crate) fn ti_find_lead(d: Decoder, input: &[u8]) -> Option<(u64, TiLead)> {
if !matches!(d.mode, InputMode::Key) || d.deferred_etx || d.at >= input.len() as u64 {
return None;
}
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
break None;
}
let k: TiPiece = ti_key_piece(d, &input[start as usize..hit as usize], false, false);
if !matches!(k.ev, Event::None) {
break None;
}
let lead: TiLead = ti_lead(input, hit, false, d.form, false, d.options);
if matches!(lead, TiLead::Key) {
{
i = hit + 1;
continue;
};
}
break Some((hit, lead));
}
}
}

/// Whether `ti_stream_key` on `prev` (`d.mode is .Key`) stalls on a `TiLead.Wait` prefix that
/// commits to `TiLead.String` when `final = true` (e.g. `ESC ] 1`, `ESC P 1`), ignoring any
/// queued Kitty text scalars so `ti_decode_step` can promote overdue prefixes while draining them.
pub(crate) fn ti_has_promotable_str_at(d: Decoder, prev: &[u8]) -> bool {
match ti_find_lead(d, prev) {
Some((hit, TiLead::Wait)) => matches!(ti_lead(prev, hit, true, d.form, false, d.options), TiLead::String(_)),
_ => false,
}
}

/// Same as [[ti_has_promotable_str_at]] when no queued Kitty text scalars remain; reused by
/// `Host` so `Host` and the decoder anchor promoted `REPLY_TIMEOUT_NS` windows identically.
pub(crate) fn ti_has_promotable_str(d: Decoder, prev: &[u8]) -> bool {
d.text_i >= d.text_n && ti_has_promotable_str_at(d, prev)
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

/// If `d` is in `InputMode.Key` and `input[d.at..]` already commits to a `TiLead.String`
/// (without completing an earlier key), enters `InputMode.String` anchored at `now` so queued
/// Kitty text drains cannot delay the string's absolute expiry.
pub(crate) fn ti_commit_queued_string(input: &[u8], d: &mut Decoder, now: u64) {
if let Some((hit, TiLead::String(kind))) = ti_find_lead(*d, input) {
ti_enter_string(input, d, hit, kind, now);
}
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

/// Drains one ready pre-report event from `bytes[0..observed]` during streaming paste without
/// advancing `observed`, refreshing `deadline` if the paste closed.
pub(crate) fn ti_drain_pre_report_paste(bytes: &[u8], d: &mut Decoder, observed: u64, deadline: &mut u64, now: u64) -> Option<Event> {
if observed == 0 {
return None;
}
let ev_pre = next_event_at(&bytes[..observed as usize], d, false, now);
if matches!(ev_pre, Event::None) {
return None;
}
*deadline = if matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming {
0
} else {
decoder_deadline(*d, bytes.len() as u64, false, now)
};
Some(ev_pre)
}

/// Delivers a trusted host report at `bytes[observed..]` out of band while `d` is in an open
/// streaming paste, draining any ready pre-report paste chunks first (leaving `observed`
/// unchanged) and retaining any 1..5 byte partial `CSI 201 ~` tail as a live buffer segment.
/// Returns `.None` without advancing `observed` if unread pre-report bytes cannot be safely held.
pub(crate) fn ti_streaming_paste_host_report(bytes: &[u8], d: &mut Decoder, observed: &mut u64, deadline: &mut u64, now: u64) -> Option<Event> {
if let Some(ev_pre) = ti_drain_pre_report_paste(bytes, d, *observed, deadline, now) {
return Some(ev_pre);
}
if *observed > TI_SPAN_MAX {
d.report_needs_compact = true;
return None;
}
if !matches!(d.mode, InputMode::Paste { .. }) || !d.paste_streaming {
return None;
}
let body: u64 = match d.mode {
InputMode::Paste { body, deadline: _, seen: _ } => body,
_ => return None,
};
let c = ti_parse_csi(bytes, *observed + 2);
let rep_ev = ti_csi_event(c, *observed, d.form, true, d.options);
if matches!(rep_ev, Event::Unknown(_)) {
return None;
}
let seg_start = if d.paste_seg_n > 0 {
d.paste_resume_at
} else {
body
};
if seg_start < *observed {
if d.paste_seg_flushing {
return None;
}
let tail_n = *observed - seg_start;
let held = d.paste_seg_len as u64;
if held + tail_n > 5 || d.paste_seg_n >= 5 {
return None;
}
let is_end_prefix = 'find_10: { for j in 0..tail_n {
if bytes[(seg_start + j) as usize] != TI_PASTE_END[(held + j) as usize] {
break 'find_10 false;
}
}
true
 };
if !is_end_prefix {
return None;
}
let idx = d.paste_seg_n as u64;
d.paste_seg_off[idx as usize] = seg_start;
d.paste_seg_end[idx as usize] = *observed;
d.paste_seg_n += 1;
d.paste_seg_len = (held + tail_n) as u8;
}
ti_form(d, rep_ev);
d.resumed = c.p0 == 49;
ti_set_meta(d, ti_span(*observed, c.end), Some(RawProtocol::Csi), false, ti_span(0, 0));
if d.paste_seg_n > 0 {
d.paste_resume_at = c.end;
d.at = d.paste_seg_off[0];
d.scan = c.end;
d.mode = InputMode::Paste { body: d.paste_seg_off[0], deadline: 0, seen: bytes.len() as u64 };
} else {
d.at = c.end;
d.scan = c.end;
d.mode = InputMode::Paste { body: c.end, deadline: 0, seen: bytes.len() as u64 };
}
*observed = c.end;
*deadline = 0;
Some(rep_ev)
}

/// Pops one queued Kitty text scalar from `d.text` and, on untrusted reads that appended new
/// bytes, advances overdue promotable prefixes, expires overdue strings, commits newly arrived
/// string prefixes, and scans non-terminating string payload before updating `observed`/`deadline`.
pub(crate) fn ti_drain_queued_text(bytes: &[u8], d: &mut Decoder, observed: &mut u64, deadline: &mut u64, now: u64, trusted_report: bool) -> Event {
if !matches!(d.mode, InputMode::Key) || d.at > bytes.len() as u64 || d.scan > bytes.len() as u64 || d.saved_len > TI_SAVED_CAP || d.paste_seg_n > 0 || d.paste_streaming || d.string_ready {
ti_clamp(d, bytes.len() as u64);
}
let obs: u64 = (*observed).min(bytes.len() as u64);
let prev = &bytes[..obs as usize];
let ev: Event = next_event_at(prev, d, false, now);
if !matches!(ev, Event::None) && !trusted_report && *observed != bytes.len() as u64 && !ti_at_needs_compact(*d) {
if matches!(d.mode, InputMode::Key) && *deadline != 0 && now >= *deadline && ti_has_promotable_str_at(*d, prev) {
let _ = ti_stream_key(prev, d, true, *deadline, false);
}
if matches!(d.mode, InputMode::String { .. }) {
decoder_expire(d, now);
}
if matches!(d.mode, InputMode::Key) && !ti_at_needs_compact(*d) {
ti_commit_queued_string(bytes, d, now);
}
if let InputMode::String { kind, deadline: str_due } = d.mode {
if !d.string_ready && (str_due == 0 || now < str_due) {
ti_scan_string_payload(bytes, d, kind);
}
}
if !ti_at_needs_compact(*d) {
*observed = bytes.len() as u64;
*deadline = decoder_deadline(*d, bytes.len() as u64, false, now);
}
}
ev
}

pub(crate) fn ti_decode_step(bytes: &[u8], d: &mut Decoder, observed: &mut u64, deadline: &mut u64, now: u64, trusted_report: bool) -> Event {
let unchanged: bool = *observed == bytes.len() as u64;
if d.text_i < d.text_n {
let ev = ti_drain_queued_text(bytes, d, observed, deadline, now, trusted_report);
if !matches!(ev, Event::None) {
return ev;
}
}
if !matches!(d.mode, InputMode::Key) || d.at > bytes.len() as u64 || d.scan > bytes.len() as u64 || d.saved_len > TI_SAVED_CAP || d.paste_seg_n > 0 || d.paste_streaming || d.string_ready {
ti_clamp(d, bytes.len() as u64);
}
if d.report_needs_compact && *observed <= TI_SPAN_MAX {
d.report_needs_compact = false;
}
if ti_at_needs_compact(*d) {
if d.resumed {
d.resumed = false;
}
return Event::None;
}
if trusted_report && *observed < bytes.len() as u64 && d.text_i >= d.text_n && matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming && ti_starts_host_report(&bytes[*observed as usize..bytes.len()]) {
return ti_streaming_paste_host_report(bytes, d, observed, deadline, now).unwrap_or(Event::None);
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
if matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming {
break Event::None;
}
if matches!(d.mode, InputMode::String { .. }) && d.string_ready {
let ready_ev = next_event_at(prev, d, false, now);
if !matches!(ready_ev, Event::None) {
break ready_ev;
}
}
let mode_due: u64 = ti_expire_open_mode(d, *observed);
{
(step, key_due, expired_str) = (step + 1, mode_due, true);
continue;
};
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
if matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming {
break Event::None;
}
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
if d.at < *observed || d.saved_len > 0 || d.text_i < d.text_n || (matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming) {
if matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming {
*deadline = 0;
}
return ev_pre;
}
*deadline = decoder_deadline(*d, bytes.len() as u64, false, now);
*observed = bytes.len() as u64;
return ev_pre;
}
if matches!(d.mode, InputMode::Paste { .. }) && d.paste_streaming {
return ti_streaming_paste_host_report(bytes, d, observed, deadline, now).unwrap_or(Event::None);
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
if matches!(first, Event::None) && ti_at_needs_compact(*d) {
return Event::None;
}
let mode_changed: bool = ti_mode_tag(d.mode) != mode_before || ti_mode_deadline(d.mode) != due_before;
let flushed: bool = expired && matches!(first, Event::None) && !mode_changed;
let ev: Event = if flushed {
ti_next_event_at(bytes, d, true, now, trusted_report)
} else {
first
};
if !matches!(ev, Event::None) && d.text_i < d.text_n && matches!(d.mode, InputMode::Key) && !ti_at_needs_compact(*d) && d.at < bytes.len() as u64 {
ti_commit_queued_string(bytes, d, now);
if let InputMode::String { kind, deadline: _ } = d.mode {
ti_scan_string_payload(bytes, d, kind);
}
}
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
/// control string, bounded bracketed paste, CSI drain, or incomplete escape prefix before it
/// despite Host/decoder clock skew. An open streaming paste (`Decoder.Options.streaming_paste`) is
/// preserved: the trusted report is delivered out of band while keeping any held partial
/// `CSI 201 ~` prefix live in `bytes` until resolved.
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
