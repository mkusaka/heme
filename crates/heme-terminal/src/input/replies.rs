//! `pkg/terminal/input/replies.blood`.
use crate::*;

// --- Terminal reply grammar ---
// Terminal replies in the input grammar. The probe consumes decoded events, not bytes.
/// An absolute lifetime, not extended by more input. Longer than both the ESC ambiguity timer
/// and the first-paint fence. Check before inspecting newly arrived bytes.
pub(crate) const REPLY_TIMEOUT_NS: u64 = 250_000_000;

pub(crate) fn ti_prefix(input: &[u8], from: u64, end: u64, prefix: &str) -> bool {
let want = prefix.as_bytes();
if from + want.len() as u64 > end {
false
} else {
rt::bytes::eq(&input[from as usize..(from + want.len() as u64) as usize], want)
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TiLead {
Key,
Wait,
String(ReplyKind),
Report { ev: Event, end: u64, proto: Option<RawProtocol>, is_cpr: bool, resumed: bool },
}

/// At any ESC (including one inside a key), look only far enough to identify a report: a
/// terminal's reply (`CSI ?`), an expected CPR (`CSI row ; col R` when `form.expect_cpr` is set),
/// or something the host or a driver wrote into the stream (`CSI =`).
pub(crate) fn ti_lead(input: &[u8], at: u64, final_: bool, form: InputForm, trusted_report: bool, opts: Options) -> TiLead {
let n: u64 = input.len() as u64 - at;
if n > 1 && input[(at + 1) as usize] == b'[' {
if n == 2 && !final_ {
TiLead::Wait
} else if n > 2 && (input[(at + 2) as usize] == b'?' || input[(at + 2) as usize] == b'=') {
let c: TiCsi = ti_parse_csi(input, at + 2);
if c.fin == 0 && !final_ {
TiLead::Wait
} else if c.fin == 1 || c.fin == 2 {
TiLead::Key
} else {
let ev: Event = ti_csi_event(c, at, form, trusted_report, opts);
if matches!(ev, Event::Unknown(_)) {
TiLead::Key
} else {
let resumed: bool = trusted_report && c.marker == 61 && c.inter == 0 && c.fin == b't' && c.p0 == 49;
TiLead::Report { ev, end: c.end, proto: Some(RawProtocol::Csi), is_cpr: false, resumed }
}
}
} else if n > 2 && form.expect_cpr && input[(at + 2) as usize].is_ascii_digit() {
match ti_scan_cpr(input, at) {
TiCprScan::Complete(end) => TiLead::Report { ev: Event::Unknown(ti_span(at, end)), end, proto: Some(RawProtocol::Csi), is_cpr: true, resumed: false },
TiCprScan::Partial => if final_ {
TiLead::Key
} else {
TiLead::Wait
},
TiCprScan::NotCpr => TiLead::Key,
}
} else {
TiLead::Key
}
} else if n == 1 {
if final_ {
TiLead::Key
} else {
TiLead::Wait
}
} else if input[(at + 1) as usize] == b'P' {
if n == 2 {
if final_ {
TiLead::Key
} else {
TiLead::Wait
}
} else {
ti_lead_one(input, at, n, final_, ReplyKind::Rgb).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Tc).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Unsupported).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Version).unwrap_or_else(|| ti_lead_unknown(input, at, n, final_, ReplyKind::UnknownDcs)))))
}
} else if input[(at + 1) as usize] == b']' {
if n == 2 {
if final_ {
TiLead::Key
} else {
TiLead::Wait
}
} else {
ti_lead_one(input, at, n, final_, ReplyKind::Foreground).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Background).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Palette).unwrap_or_else(|| ti_lead_unknown(input, at, n, final_, ReplyKind::UnknownOsc))))
}
} else if input[(at + 1) as usize] == b'_' || input[(at + 1) as usize] == b'^' || input[(at + 1) as usize] == b'X' {
if n == 2 {
if final_ {
TiLead::Key
} else {
TiLead::Wait
}
} else {
ti_lead_unknown(input, at, n, final_, ReplyKind::UnknownSt)
}
} else {
TiLead::Key
}
}

/// Frame any unrecognized OSC/DCS/APC/PM/SOS string starting at `at` (`n >= 3`).
/// A bare 2-byte `ESC ]` / `ESC P` immediately followed by another escape sequence (not `ESC \\`)
/// stays a key so an interrupting reply right after `Alt+]` or `Alt+P` preserves both.
pub(crate) fn ti_lead_unknown(input: &[u8], at: u64, n: u64, final_: bool, kind: ReplyKind) -> TiLead {
if input[(at + 2) as usize] == 27 {
if n == 3 {
if final_ {
TiLead::Key
} else {
TiLead::Wait
}
} else if input[(at + 3) as usize] == 92 {
TiLead::String(kind)
} else {
TiLead::Key
}
} else {
TiLead::String(kind)
}
}

pub(crate) fn ti_end_string(d: &mut Decoder, at: u64) {
d.at = at;
d.mode = InputMode::Key;
d.scan = 0;
d.overflow = false;
d.reply_esc = false;
d.string_ready = false;
ti_clear_paste_state(d);
d.drain_proto = None;
}

pub(crate) fn ti_lead_one(input: &[u8], at: u64, n: u64, final_: bool, kind: ReplyKind) -> Option<TiLead> {
let prefix: Str = ti_reply_prefix(kind);
let want = prefix.as_bytes();
let k: u64 = n.min(want.len() as u64);
let matches: bool = if k <= 2 {
true
} else {
rt::bytes::eq(&input[(at + 2) as usize..(at + k) as usize], &want[2..k as usize])
};
if matches && k == prefix.len() as u64 {
Some(TiLead::String(kind))
} else if matches && !final_ {
Some(TiLead::Wait)
} else {
None
}
}

/// Advances `d.scan` over non-terminating payload bytes of an active `InputMode.String` without
/// emitting an event. Resets `d.string_ready = false` on entry, advances past a trailing `ESC`
/// with `d.reply_esc = true` so `ST` can match on the next read, and stops on ETX, OSC BEL, or
/// ST `\` with `d.string_ready = true` so expiry does not discard an already-completed frame or
/// leak its terminator.
pub(crate) fn ti_scan_string_payload(input: &[u8], d: &mut Decoder, kind: ReplyKind) {
d.string_ready = false;
let start = d.at;
let limit = ti_string_limit(*d);
let allow_bel = matches!(kind, ReplyKind::Foreground | ReplyKind::Background | ReplyKind::Palette | ReplyKind::UnknownOsc);
{
let mut i: u64 = d.scan;
loop {
if i >= input.len() as u64 {
if input.len() as u64 >= start && input.len() as u64 - start > limit {
ti_discard_over(d);
}
d.scan = input.len() as u64;
if d.overflow {
d.at = input.len() as u64;
}
break;
}
if d.reply_esc {
let b = input[i as usize];
if b == 3 || b == 92 || (allow_bel && b == 7) {
d.scan = i;
d.string_ready = true;
break;
}
if i >= start && i - start >= limit {
ti_discard_over(d);
}
d.reply_esc = b == 27;
{
i = i + 1;
continue;
};
}
let hit = if allow_bel {
rt::bytes::find_byte3(input, i, input.len() as u64, 3, 27, 7)
} else {
rt::bytes::find_byte2(input, i, input.len() as u64, 3, 27)
};
if hit >= input.len() as u64 {
if input.len() as u64 >= start && input.len() as u64 - start > limit {
ti_discard_over(d);
}
d.scan = input.len() as u64;
if d.overflow {
d.at = input.len() as u64;
}
break;
}
let b = input[hit as usize];
if b == 3 || (allow_bel && b == 7) {
d.scan = hit;
d.string_ready = true;
break;
}
if hit >= start && hit - start >= limit {
ti_discard_over(d);
}
d.reply_esc = true;
{
i = hit + 1;
continue;
};
}
}
}

/// Effective control-string byte cap for `d`, clamped to `TI_SPAN_MAX` (`0` discards every string).
#[inline]
pub(crate) fn ti_string_limit(d: Decoder) -> u64 {
d.options.max_string_bytes.min(TI_SPAN_MAX)
}

/// Aborts an open control string on ETX (`0x03`) at `etx_at`, counting overflow past
/// `ti_string_limit(d)`. When `etx_at > TI_SPAN_MAX`, preserves the active `InputMode.String`
/// deadline (clearing `d.string_ready` so expiry stays active before compaction) and latches
/// `d.deferred_etx` so compaction and retry deliver Ctrl+C independently of any saved `ESC` even
/// after expiry.
pub(crate) fn ti_string_etx(d: &mut Decoder, start: u64, etx_at: u64) -> Event {
if etx_at > start && etx_at - start > ti_string_limit(*d) {
ti_discard_over(d);
}
if etx_at > TI_SPAN_MAX {
d.at = etx_at;
d.scan = etx_at;
d.reply_esc = false;
d.string_ready = false;
d.deferred_etx = true;
return Event::None;
}
ti_end_string(d, etx_at + 1);
ti_set_meta(d, ti_span(etx_at, etx_at + 1), None, false, ti_span(0, 0));
ti_control(3)
}

/// A committed string owns bytes through BEL/ST. Keep only its framing past `ti_string_limit(d)`
/// bytes. ETX interrupts immediately; it is never payload in any of the supported reports.
pub(crate) fn ti_string(input: &[u8], d: &mut Decoder, kind: ReplyKind) -> Event {
let start = d.at;
ti_scan_string_payload(input, d, kind);
if !d.string_ready || d.scan >= input.len() as u64 {
return Event::None;
}
let idx = d.scan;
let b = input[idx as usize];
if b == 3 {
return ti_string_etx(d, start, idx);
}
if idx >= start && idx - start >= ti_string_limit(*d) {
ti_discard_over(d);
}
let body_end = if d.reply_esc && b == 92 {
if idx > start {
idx - 1
} else {
start
}
} else {
idx
};
let span = ti_span(start, idx + 1);
let over = d.overflow;
let ev: Event = if over {
Event::Unknown(span)
} else {
ti_string_event(kind, input, start, body_end, idx + 1)
};
ti_end_string(d, idx + 1);
ti_set_meta(d, span, Some(ti_reply_protocol(kind)), false, ti_span(0, 0));
d.last_overflow = over;
ev
}

/// Reads one to four hex digits from `at` up to `end`, rounded to 0..=255 (256 if empty or over 4).
pub(crate) fn ti_channel(input: &[u8], at: &mut u64, end: u64) -> u32 {
let start: u64 = *at;
{
let (mut v, mut max): (u32, u32) = (0, 0);
loop {
let d: u8 = if *at == end {
255
} else {
rt::enc::HEX_VALUES[input[*at as usize] as u64 as usize]
};
if d > 15 {
break if max == 0 {
256
} else {
(v * 255 + max / 2) / max
};
} else if *at - start == 4 {
break 256;
} else {
*at = *at + 1;
{
(v, max) = (v * 16 + d as u32, max * 16 + 15);
continue;
};
}
}
}
}

/// `rgb:R/G/B` or `#` hex (3, 6, 9, or 12 digits) from `from` to `end`, as 24-bit RGB.
pub(crate) fn ti_rgb(input: &[u8], from: u64, end: u64) -> Option<u32> {
if from < end && input[from as usize] == b'#' {
let digits = end - from - 1;
if digits < 3 || digits > 12 || digits % 3 != 0 {
return None;
}
let width = digits / 3;
let mut at = from + 1;
let mut rgb: u32 = 0;
for _i in 0u64..3 {
let stop = at + width;
let ch = ti_channel(input, &mut at, stop);
if ch > 255 || at != stop {
return None;
}
rgb = (rgb << 8) | ch;
}
return Some(rgb);
}
if !ti_prefix(input, from, end, "rgb:") {
None
} else {
let mut at: u64 = from + 4;
let r: u32 = ti_channel(input, &mut at, end);
if r > 255 || at == end || input[at as usize] != b'/' {
None
} else {
at = at + 1;
let g: u32 = ti_channel(input, &mut at, end);
if g > 255 || at == end || input[at as usize] != b'/' {
None
} else {
at = at + 1;
let b: u32 = ti_channel(input, &mut at, end);
if b > 255 || at != end {
None
} else {
Some((r << 16) | (g << 8) | b)
}
}
}
}
}

/// A matched prefix owns its payload. These shapes are input grammar, not outstanding queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReplyKind {
Rgb,
Tc,
Unsupported,
Version,
UnknownDcs,
Foreground,
Background,
Palette,
UnknownOsc,
UnknownSt,
}
rt::shown_piece!(ReplyKind);
impl std::fmt::Display for ReplyKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ReplyKind::Rgb => f.write_str("ReplyKind.Rgb"),
ReplyKind::Tc => f.write_str("ReplyKind.Tc"),
ReplyKind::Unsupported => f.write_str("ReplyKind.Unsupported"),
ReplyKind::Version => f.write_str("ReplyKind.Version"),
ReplyKind::UnknownDcs => f.write_str("ReplyKind.UnknownDcs"),
ReplyKind::Foreground => f.write_str("ReplyKind.Foreground"),
ReplyKind::Background => f.write_str("ReplyKind.Background"),
ReplyKind::Palette => f.write_str("ReplyKind.Palette"),
ReplyKind::UnknownOsc => f.write_str("ReplyKind.UnknownOsc"),
ReplyKind::UnknownSt => f.write_str("ReplyKind.UnknownSt"),
}
}
}

/// Raw protocol family for a committed `ReplyKind`.
pub(crate) fn ti_reply_protocol(kind: ReplyKind) -> RawProtocol {
match kind {
ReplyKind::Foreground | ReplyKind::Background | ReplyKind::Palette | ReplyKind::UnknownOsc => RawProtocol::Osc,
ReplyKind::Rgb | ReplyKind::Tc | ReplyKind::Unsupported | ReplyKind::Version | ReplyKind::UnknownDcs => RawProtocol::Dcs,
ReplyKind::UnknownSt => RawProtocol::Apc,
}
}

pub(crate) fn ti_reply_prefix(kind: ReplyKind) -> Str {
match kind {
ReplyKind::Rgb => Str::lit("\u{1b}P1+r524742"),
ReplyKind::Tc => Str::lit("\u{1b}P1+r5463"),
ReplyKind::Unsupported => Str::lit("\u{1b}P0+r"),
ReplyKind::Version => Str::lit("\u{1b}P>|"),
ReplyKind::UnknownDcs => Str::lit("\u{1b}P"),
ReplyKind::Foreground => Str::lit("\u{1b}]10;"),
ReplyKind::Background => Str::lit("\u{1b}]11;"),
ReplyKind::Palette => Str::lit("\u{1b}]4;"),
ReplyKind::UnknownOsc => Str::lit("\u{1b}]"),
ReplyKind::UnknownSt => Str::lit("\u{1b}_"),
}
}

/// XTGETTCAP Tc value: empty means the capability exists, else `=` followed by a non-empty even number of hex digits.
pub(crate) fn ti_is_tc_val(input: &[u8], body: u64, end: u64) -> bool {
if body == end {
return true;
}
if body + 1 >= end || input[body as usize] != b'=' {
return false;
}
let val_len = end - (body + 1);
if val_len % 2 != 0 {
return false;
}
for i in (body + 1)..end {
if !rt::text::is_ascii_hexdigit(input[i as usize]) {
return false;
}
}
true
}

/// Accepts empty, `=38` (`"8"`), or case-insensitive `=382f382f38` (`"8/8/8"`) XTGETTCAP RGB values.
pub(crate) fn ti_is_rgb_val(input: &[u8], body: u64, end: u64) -> bool {
if body == end || (end == body + 3 && ti_prefix(input, body, end, "=38")) {
true
} else if end == body + 11 && input[body as usize] == b'=' {
let want: Str = Str::lit("382f382f38");
'find_5: { for i in 0u64..10 {
let b: u8 = input[(body + 1 + i) as usize];
let lo: u8 = if b >= b'A' && b <= b'Z' {
b + 32
} else {
b
};
if lo != want.as_bytes()[i as usize] {
break 'find_5 false;
}
}
true
 }
} else {
false
}
}

/// Whether `input[at..end]` starts an XTVERSION version token after a space (trailing end,
/// `(`, ASCII digit, `v`/`V` + digit, or `next-` + digit).
pub(crate) fn ti_version_starts_at(input: &[u8], at: u64, end: u64) -> bool {
if at >= end {
true
} else {
let b: u8 = input[at as usize];
b == b'(' || (b >= b'0' && b <= b'9') || ((b == b'v' || b == b'V') && at + 1 < end && input[(at + 1) as usize] >= b'0' && input[(at + 1) as usize] <= b'9') || (ti_prefix(input, at, end, "next-") && at + 5 < end && input[(at + 5) as usize] >= b'0' && input[(at + 5) as usize] <= b'9')
}
}

pub(crate) fn ti_string_event(kind: ReplyKind, input: &[u8], esc: u64, end: u64, after: u64) -> Event {
let body: u64 = esc + ti_reply_prefix(kind).len() as u64;
let unknown: Event = Event::Unknown(ti_span(esc, after));
if body > end || end > input.len() as u64 {
return unknown;
}
match kind {
ReplyKind::Unsupported | ReplyKind::UnknownDcs | ReplyKind::UnknownOsc | ReplyKind::UnknownSt => unknown,
ReplyKind::Rgb => if ti_is_rgb_val(input, body, end) {
Event::Truecolor
} else {
unknown
},
ReplyKind::Tc => if ti_is_tc_val(input, body, end) {
Event::Truecolor
} else {
unknown
},
ReplyKind::Foreground => match ti_rgb(input, body, end) {
Some(value) => Event::Foreground(value),
None => unknown,
},
ReplyKind::Version => {
let xt = &input[body as usize..end as usize];
if !cap_is_clean_text(xt) {
unknown
} else {
match cap_parse_xtversion_clean(xt) {
Some(parsed) => if matches!(parsed.kind, Kind::Unknown) {
unknown
} else {
Event::TermVersion { kind: parsed.kind, major: parsed.major, minor: parsed.minor, patch: parsed.patch }
},
None => unknown,
}
}
},
ReplyKind::Palette => {
let mut at: u64 = body;
let slot: u64 = {
let mut n: u64 = 0;
loop {
if at < end && input[at as usize] >= b'0' && input[at as usize] <= b'9' && n < 1000 {
let d: u64 = (input[at as usize] - 48) as u64;
at = at + 1;
{
n = n * 10 + d;
continue;
};
} else {
break n;
}
}
};
if at == body || slot > 255 || at == end || input[at as usize] != b';' {
unknown
} else {
match ti_rgb(input, at + 1, end) {
Some(value) => Event::Palette { slot: slot as u8, rgb: value },
None => unknown,
}
}
},
ReplyKind::Background => match ti_rgb(input, body, end) {
Some(value) => {
let r: u32 = (value >> 16) & 255;
let g: u32 = (value >> 8) & 255;
let b: u32 = value & 255;
Event::Background { light: 299 * r + 587 * g + 114 * b >= 128000, rgb: Some(value) }
},
None => unknown,
},
}
}
