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
Report { ev: Event, end: u64, resumed: bool },
}

/// At any ESC (including one inside a key), look only far enough to identify a report: a
/// terminal's reply (`CSI ?`) or something the host or a driver wrote into the stream (`CSI =`).
pub(crate) fn ti_lead(input: &[u8], at: u64, final_: bool, form: InputForm, trusted_report: bool) -> TiLead {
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
let ev: Event = ti_csi_event(c, at, form, trusted_report);
if matches!(ev, Event::Unknown(_)) {
TiLead::Key
} else {
let resumed: bool = trusted_report && c.marker == 61 && c.inter == 0 && c.fin == b't' && c.p0 == 49;
TiLead::Report { ev, end: c.end, resumed }
}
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
ti_lead_one(input, at, n, final_, ReplyKind::Rgb).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Tc).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Unsupported).unwrap_or_else(|| ti_lead_one(input, at, n, final_, ReplyKind::Version).unwrap_or_else(|| ti_lead_unknown(input, at, n, final_, ReplyKind::UnknownSt)))))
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

/// A committed string owns bytes through BEL/ST. Keep only its framing past 128 bytes. ETX
/// interrupts immediately; it is never payload in any of the supported reports.
pub(crate) fn ti_string(input: &[u8], d: &mut Decoder, kind: ReplyKind) -> Event {
let start: u64 = d.at;
let allow_bel: bool = kind == ReplyKind::Foreground || kind == ReplyKind::Background || kind == ReplyKind::Palette || kind == ReplyKind::UnknownOsc;
{
let mut i: u64 = d.scan;
loop {
if i >= input.len() as u64 {
d.scan = input.len() as u64;
if d.overflow {
d.at = input.len() as u64;
}
break Event::None;
}
if d.reply_esc {
let b: u8 = input[i as usize];
if b == 3 {
ti_end_string(d, i + 1);
break ti_control(b);
}
if i >= start && i - start >= 128 {
d.overflow = true;
}
if b == 92 || (allow_bel && b == 7) {
let st: bool = b == 92;
let body_end: u64 = if st {
if i > start {
i - 1
} else {
start
}
} else {
i
};
let ev: Event = if d.overflow {
Event::Unknown(ti_span(start, i + 1))
} else {
ti_string_event(kind, input, start, body_end, i + 1)
};
ti_end_string(d, i + 1);
break ev;
}
d.reply_esc = b == 27;
{
i = i + 1;
continue;
};
}
let hit: u64 = if allow_bel {
rt::bytes::find_byte3(input, i, input.len() as u64, 3, 27, 7)
} else {
rt::bytes::find_byte2(input, i, input.len() as u64, 3, 27)
};
if hit >= input.len() as u64 {
if input.len() as u64 >= start && input.len() as u64 - start > 128 {
d.overflow = true;
}
d.scan = input.len() as u64;
if d.overflow {
d.at = input.len() as u64;
}
break Event::None;
}
let b: u8 = input[hit as usize];
if b == 3 {
ti_end_string(d, hit + 1);
break ti_control(b);
}
if hit >= start && hit - start >= 128 {
d.overflow = true;
}
if allow_bel && b == 7 {
let ev: Event = if d.overflow {
Event::Unknown(ti_span(start, hit + 1))
} else {
ti_string_event(kind, input, start, hit, hit + 1)
};
ti_end_string(d, hit + 1);
break ev;
}
d.reply_esc = true;
{
i = hit + 1;
continue;
};
}
}
}

/// XParseColor rgb:R/G/B permits one to four digits per channel, each scaled independently.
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

/// `rgb:R/G/B` from `at` to exactly `end`, as 24-bit RGB.
pub(crate) fn ti_rgb(input: &[u8], from: u64, end: u64) -> Option<u32> {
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
ReplyKind::Foreground => f.write_str("ReplyKind.Foreground"),
ReplyKind::Background => f.write_str("ReplyKind.Background"),
ReplyKind::Palette => f.write_str("ReplyKind.Palette"),
ReplyKind::UnknownOsc => f.write_str("ReplyKind.UnknownOsc"),
ReplyKind::UnknownSt => f.write_str("ReplyKind.UnknownSt"),
}
}
}

pub(crate) fn ti_reply_prefix(kind: ReplyKind) -> Str {
match kind {
ReplyKind::Rgb => Str::lit("\u{1b}P1+r524742"),
ReplyKind::Tc => Str::lit("\u{1b}P1+r5463"),
ReplyKind::Unsupported => Str::lit("\u{1b}P0+r"),
ReplyKind::Version => Str::lit("\u{1b}P>|"),
ReplyKind::Foreground => Str::lit("\u{1b}]10;"),
ReplyKind::Background => Str::lit("\u{1b}]11;"),
ReplyKind::Palette => Str::lit("\u{1b}]4;"),
ReplyKind::UnknownOsc => Str::lit("\u{1b}]"),
ReplyKind::UnknownSt => Str::lit("\u{1b}_"),
}
}

/// Accepts empty, `=38` (`"8"`), or case-insensitive `=382f382f38` (`"8/8/8"`) XTGETTCAP RGB values.
pub(crate) fn ti_is_rgb_val(input: &[u8], body: u64, end: u64) -> bool {
if body == end || (end == body + 3 && ti_prefix(input, body, end, "=38")) {
true
} else if end == body + 11 && input[body as usize] == b'=' {
let want: Str = Str::lit("382f382f38");
'find_3: { for i in 0u64..10 {
let b: u8 = input[(body + 1 + i) as usize];
let lo: u8 = if b >= b'A' && b <= b'Z' {
b + 32
} else {
b
};
if lo != want.as_bytes()[i as usize] {
break 'find_3 false;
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
ReplyKind::Unsupported => unknown,
ReplyKind::UnknownOsc => unknown,
ReplyKind::UnknownSt => unknown,
ReplyKind::Rgb => if ti_is_rgb_val(input, body, end) {
Event::Truecolor
} else {
unknown
},
ReplyKind::Tc => if body == end {
Event::Truecolor
} else {
unknown
},
ReplyKind::Foreground => match ti_rgb(input, body, end) {
Some(value) => Event::Foreground(value),
None => unknown,
},
ReplyKind::Version => {
let mut first_space: u64 = end;
let mut stop: u64 = {
let mut i: u64 = body;
loop {
if i >= end || input[i as usize] == b'(' {
break i;
} else if input[i as usize] == b' ' {
if first_space == end {
first_space = i;
}
let mut j: u64 = i + 1;
while j < end && input[j as usize] == b' ' {
j = j + 1;
}
if ti_version_starts_at(input, j, end) {
break i;
} else {
{
i = j;
continue;
};
}
} else {
{
i = i + 1;
continue;
};
}
}
};
let mut name_end: u64 = stop;
while name_end > body && input[(name_end - 1) as usize] == b' ' {
name_end = name_end - 1;
}
let program: Str = bytes_to_str(&input[body as usize..name_end as usize]).unwrap_or_default();
let mut detected: Kind = term_kind_from_name(&program);
if matches!(detected, Kind::Unknown) && first_space < name_end {
let single: Str = bytes_to_str(&input[body as usize..first_space as usize]).unwrap_or_default();
let single_kind: Kind = term_kind_from_name(&single);
if !matches!(single_kind, Kind::Unknown) {
detected = single_kind;
stop = first_space;
}
}
if matches!(detected, Kind::Unknown) {
unknown
} else {
let mut vs: u64 = stop;
while vs < end && (input[vs as usize] == b' ' || input[vs as usize] == b'(') {
vs = vs + 1;
}
let mut ve: u64 = end;
while ve > vs && (input[(ve - 1) as usize] == b')' || input[(ve - 1) as usize] == b' ') {
ve = ve - 1;
}
if vs + 1 < ve && (input[vs as usize] == b'v' || input[vs as usize] == b'V') && input[(vs + 1) as usize] >= b'0' && input[(vs + 1) as usize] <= b'9' {
vs = vs + 1;
}
let ver_s_own__;
let ver_s: &str = if vs < ve {
ver_s_own__ = bytes_to_str(&input[vs as usize..ve as usize]).unwrap_or_default();
&*ver_s_own__
} else {
""
};
let (major, minor, patch) = parse_version_triple(ver_s);
Event::TermVersion { kind: detected, major, minor, patch }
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
