//! `pkg/terminal/caps_replies.blood`.
use crate::*;

/// Status carried by a validated Kitty graphics APC reply (`OK` vs structured error).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
Ok,
Error,
}
rt::shown_piece!(Status);
impl std::fmt::Display for Status {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Status::Ok => f.write_str("Status.Ok"),
Status::Error => f.write_str("Status.Error"),
}
}
}

/// Parsed Kitty graphics APC reply (`ESC _ G <control> ; <status> ESC \`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KittyApcReply {
pub image_id: u32,
pub placement_id: Option<u32>,
pub image_number: Option<u32>,
pub status: Status,
}
rt::shown_piece!(KittyApcReply);
impl std::fmt::Display for KittyApcReply {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "KittyApcReply {{ image_id: {}, placement_id: {}, image_number: {}, status: {} }}", self.image_id, rt::Shown(&self.placement_id), rt::Shown(&self.image_number), self.status)
}
}

/// Maximum byte length retained for `Caps.term_name` and `Caps.term_version` (UTF-8 boundary safe).
pub(crate) const CAP_MAX_TERM_NAME: u64 = 64;

pub(crate) const CAP_MAX_TERM_VERSION: u64 = 64;

/// Probe image ID sent by `write_caps_probe_extended` for Kitty graphics detection.
pub(crate) const KITTY_GRAPHICS_PROBE_ID: u32 = 31337;

/// Maximum Kitty graphics APC reply frame size accepted by `parse_kitty_apc_reply`.
pub(crate) const KITTY_APC_MAX_LEN: u64 = 4096;

/// Query ID used for OSC 99 desktop notification capability probes and replies.
pub(crate) const CAP_NOTIFY_QUERY_ID: &str = "opentui-notifications";

#[derive(Clone, Copy, Debug)]
pub(crate) struct CapChange {
pub(crate) any: bool,
pub(crate) visible: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CapXtversionParsed {
pub(crate) kind: Kind,
pub(crate) name_end: u64,
pub(crate) ver_start: u64,
pub(crate) ver_end: u64,
pub(crate) major: u16,
pub(crate) minor: u16,
pub(crate) patch: u16,
}

/// Whether `bytes` is valid UTF-8 free of terminal hazards (C0, DEL, C1, line/paragraph
/// separators, and BiDi controls) using `pkg/terminal/sanitize.blood`.
pub(crate) fn cap_is_clean_text(bytes: &[u8]) -> bool {
let mut at = tsan_skip_ascii(bytes, 0);
while at < bytes.len() as u64 {
let (cp, step, ok) = tsan_decode(bytes, at);
if !ok || is_term_hazard(cp) {
return false;
}
at = tsan_skip_ascii(bytes, at + step);
}
true
}

pub(crate) fn cap_is_hex_bytes(b: &[u8]) -> bool {
if b.is_empty() {
return false;
}
for &c in b.iter() {
if !rt::text::is_ascii_hexdigit(c) {
return false;
}
}
true
}

/// Parses an all-digit ASCII decimal slice into a `u32`, rejecting empty input, signs,
/// non-digits, and values exceeding `std.u32.MAX`.
pub(crate) fn cap_parse_dec_u32_strict(bytes: &[u8]) -> Option<u32> {
let mut at: u64 = 0;
let val = match rt::bytes::parse_u64(bytes, 10, &mut at) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return None, Err(rt::OneOf2::B(Overflow {  })) => return None, };
if at != bytes.len() as u64 || val > u32::MAX as u64 {
return None;
}
Some(val as u32)
}

/// Parses an all-digit ASCII decimal slice into a `u32`, saturating at `std.u32.MAX` for monotonic version checks.
pub(crate) fn cap_parse_dec_u32_sat(bytes: &[u8]) -> Option<u32> {
if bytes.is_empty() {
return None;
}
let mut value: u64 = 0;
let max_u32 = u32::MAX as u64;
for &b in bytes.iter() {
if !b.is_ascii_digit() {
return None;
}
if value < max_u32 {
let digit = (b - b'0') as u64;
if value > (max_u32 - digit) / 10 {
value = max_u32;
} else {
value = value * 10 + digit;
}
}
}
Some(value as u32)
}

pub(crate) fn cap_semantic_version_at_least(vb: &[u8], req_maj: u32, req_min: u32) -> bool {
let dash = rt::bytes::find_byte_opt(vb, b'-');
let core = match dash {
Some(d) => &vb[..d as usize],
None => vb,
};
let mut fields: [&[u8]; 3] = [&b""[..], &b""[..], &b""[..]];
let mut count: u64 = 0;
let mut start: u64 = 0;
let mut i: u64 = 0;
while i <= core.len() as u64 {
if i == core.len() as u64 || core[i as usize] == b'.' {
if count >= 3 {
return false;
}
fields[count as usize] = &core[start as usize..i as usize];
count += 1;
start = i + 1;
}
i += 1;
}
if count != 3 {
return false;
}
let Some(major) = cap_parse_dec_u32_sat(fields[0]) else {
return false;
};
let Some(minor) = cap_parse_dec_u32_sat(fields[1]) else {
return false;
};
let Some(patch) = cap_parse_dec_u32_sat(fields[2]) else {
return false;
};
if major > req_maj || (major == req_maj && minor > req_min) {
return true;
}
if major != req_maj || minor != req_min {
return false;
}
if patch > 0 {
return true;
}
let Some(d_at) = dash else {
return true;
};
let suffix = &vb[(d_at + 1) as usize..vb.len()];
let mut parts: [&[u8]; 3] = [&b""[..], &b""[..], &b""[..]];
let mut pc: u64 = 0;
let mut ps: u64 = 0;
let mut j: u64 = 0;
while j <= suffix.len() as u64 {
if j == suffix.len() as u64 || suffix[j as usize] == b'-' {
if pc >= 3 {
return false;
}
parts[pc as usize] = &suffix[ps as usize..j as usize];
pc += 1;
ps = j + 1;
}
j += 1;
}
if pc != 2 {
return false;
}
let commits = parts[0];
let revision = parts[1];
if commits.is_empty() || revision.len() < 2 || revision[0] != b'g' {
return false;
}
if matches!(cap_parse_dec_u32_sat(commits), None) {
return false;
}
cap_is_hex_bytes(&revision[1..revision.len()])
}

pub(crate) fn cap_is_wez_sep(c: u8) -> bool {
c == b'-' || c == b'.' || c == b'_'
}

pub(crate) fn cap_wezterm_build_at_least(vb: &[u8], required_date: u32) -> bool {
let mut fields: [&[u8]; 3] = [&b""[..], &b""[..], &b""[..]];
let mut count: u64 = 0;
let mut start: u64 = 0;
let mut i: u64 = 0;
while i <= vb.len() as u64 {
if i == vb.len() as u64 || cap_is_wez_sep(vb[i as usize]) {
let field = &vb[start as usize..i as usize];
if count < 3 {
fields[count as usize] = field;
} else if field.is_empty() {
return false;
}
count += 1;
start = i + 1;
}
i += 1;
}
if count < 3 {
return false;
}
let date_text = fields[0];
let time_text = fields[1];
let hash_text = fields[2];
if date_text.len() != 8 || time_text.len() != 6 || hash_text.len() != 8 {
return false;
}
if !cap_is_hex_bytes(hash_text) {
return false;
}
let Some(year_u32) = cap_parse_dec_u32_strict(&date_text[..4]) else {
return false;
};
let Some(month_u32) = cap_parse_dec_u32_strict(&date_text[4..6]) else {
return false;
};
let Some(day_u32) = cap_parse_dec_u32_strict(&date_text[6..8]) else {
return false;
};
let year = year_u32 as u64;
let month = month_u32 as u64;
let day = day_u32 as u64;
if month < 1 || month > 12 || day < 1 {
return false;
}
let leap = (year % 4 == 0) && (year % 100 != 0 || year % 400 == 0);
let days: [u8; 12] = [31, if leap {
29
} else {
28
}, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
if day > days[(month - 1) as usize] as u64 {
return false;
}
let Some(hour) = cap_parse_dec_u32_strict(&time_text[..2]) else {
return false;
};
let Some(min) = cap_parse_dec_u32_strict(&time_text[2..4]) else {
return false;
};
let Some(sec) = cap_parse_dec_u32_strict(&time_text[4..6]) else {
return false;
};
if hour > 23 || min > 59 || sec > 59 {
return false;
}
let Some(date_val) = cap_parse_dec_u32_strict(date_text) else {
return false;
};
date_val >= required_date
}

/// Parses an already-validated (`cap_is_clean_text`) XTVERSION body (`name(ver)` or `name ver`)
/// without allocating, returning the detected `Kind`, name/version byte spans into `body`, and
/// the numeric version triple parsed from the full version token. Shared by `ti_string_event` and
/// `Caps.apply_reply_raw`.
pub(crate) fn cap_parse_xtversion_clean(body: &[u8]) -> Option<CapXtversionParsed> {
let n = body.len() as u64;
if n == 0 {
return None;
}
let mut first_space = n;
let mut stop: u64 = {
let mut i: u64 = 0;
loop {
if i >= n || body[i as usize] == b'(' {
break i;
} else if body[i as usize] == b' ' {
if first_space == n {
first_space = i;
}
let mut j = i + 1;
while j < n && body[j as usize] == b' ' {
j += 1;
}
if ti_version_starts_at(body, j, n) {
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
let mut name_end = stop;
while name_end > 0 && body[(name_end - 1) as usize] == b' ' {
name_end -= 1;
}
let mut detected = cap_term_kind_from_bytes(&body[..name_end as usize]);
if matches!(detected, Kind::Unknown) && first_space < name_end {
let single_kind = cap_term_kind_from_bytes(&body[..first_space as usize]);
if !matches!(single_kind, Kind::Unknown) {
detected = single_kind;
name_end = first_space;
stop = first_space;
}
}
if name_end == 0 {
return None;
}
let mut vs = stop;
while vs < n && (body[vs as usize] == b' ' || body[vs as usize] == b'(') {
vs += 1;
}
let mut ve = vs;
while ve < n && body[ve as usize] != b' ' && body[ve as usize] != b'(' && body[ve as usize] != b')' {
ve += 1;
}
if vs + 1 < ve && (body[vs as usize] == b'v' || body[vs as usize] == b'V') && body[(vs + 1) as usize].is_ascii_digit() {
vs += 1;
}
let ver_b = if ve > vs {
&body[vs as usize..ve as usize]
} else {
&b""[..]
};
let (major, minor, patch) = cap_parse_version_triple_bytes(ver_b);
let v_start = if ve > vs {
vs
} else {
0
};
let v_end = if ve > vs {
ve
} else {
0
};
Some(CapXtversionParsed { kind: detected, name_end, ver_start: v_start, ver_end: v_end, major, minor, patch })
}

/// Canonical XTVERSION applier shared by `Caps.apply_event(.TermVersion)` and `Caps.apply_reply_raw`.
/// Callers pass already-clean, capped `name`/`version` strings alongside uncapped `raw_ver` bytes
/// for full-precision version threshold checks.
pub(crate) fn cap_apply_xtversion(c: &mut Caps, kind: Kind, name: Str, version: Str, raw_ver: Option<&[u8]>, major: u16, minor: u16, patch: u16) -> CapChange {
let mut ch = CapChange { any: false, visible: false };
if c.term_name != name {
c.term_name = name;
ch.any = true;
}
if c.term_version != version {
c.term_version = version;
ch.any = true;
}
if !c.from_xtversion {
c.from_xtversion = true;
ch.any = true;
}
if c.kind != kind {
c.kind = kind;
ch.any = true;
}
if c.ver_major != major {
c.ver_major = major;
ch.any = true;
}
if c.ver_minor != minor {
c.ver_minor = minor;
ch.any = true;
}
if c.ver_patch != patch {
c.ver_patch = patch;
ch.any = true;
}
let was_mux = c.mux;
let was_inscreen = c.in_screen;
if matches!(kind, Kind::Tmux) {
c.mux = Mux::Tmux;
c.in_screen = false;
} else if matches!(kind, Kind::Zellij) {
c.mux = Mux::Zellij;
c.in_screen = false;
} else if matches!(kind, Kind::Screen) {
c.mux = Mux::Screen;
c.in_screen = true;
} else if matches!(kind, Kind::Kitty) {
if !c.kitty_keyboard {
c.kitty_keyboard = true;
ch.any = true;
}
if !c.bracketed_paste_queried && !c.bracketed_paste {
c.bracketed_paste = true;
ch.any = true;
}
} else if matches!(kind, Kind::VSCode) {
if c.kitty_keyboard {
c.kitty_keyboard = false;
ch.any = true;
}
}
if c.mux != was_mux || c.in_screen != was_inscreen {
ch.any = true;
}
let tv_bytes = c.term_version.as_bytes();
let check_ver = match raw_ver {
Some(rv) => rv,
None => tv_bytes,
};
let foot_sixel = matches!(kind, Kind::Foot) && cap_semantic_version_at_least(check_ver, 1, 2);
let wez_sixel = matches!(kind, Kind::WezTerm) && cap_wezterm_build_at_least(check_ver, 20200620);
let inferred_sixel = foot_sixel || wez_sixel;
if c.xt_sixel != inferred_sixel {
c.xt_sixel = inferred_sixel;
ch.any = true;
}
let vte_ver_hyper = matches!(kind, Kind::Vte) && (match cap_parse_dec_u32_sat(check_ver) {
Some(num) => num >= 5202,
None => cap_vte_triple_is_hyperlink(major, minor, patch),
});
let hyperlink = cap_identity_is_hyperlink(&c.term_name, kind) || vte_ver_hyper;
if c.xt_hyperlink != hyperlink {
c.xt_hyperlink = hyperlink;
ch.any = true;
}
let pol = cap_reconcile_xt_policies(c, kind, major, minor);
if pol.any {
ch.any = true;
}
if pol.visible {
ch.visible = true;
}
ch
}

/// Reconciles override- and policy-governed XTVERSION capabilities (width, graphics, colour,
/// OSC 8/52, REP, `bce`, glyphs, notifications, `explicit_cursor_pos`, and `width_method`) from
/// stored unforced XTVERSION and probe decisions (`c.xt_hyperlink`, `c.xt_sixel`, `c.probed_*`,
/// `c.term_name`, `kind`, `major`, `minor`) and active overrides. `force_truecolor` promotes
/// non-Mono terminals and restores GNU Screen's `.C256` cap when cleared. Shared by fresh and
/// settled XTVERSION paths.
pub(crate) fn cap_reconcile_xt_policies(c: &mut Caps, kind: Kind, major: u16, minor: u16) -> CapChange {
let mut ch = CapChange { any: false, visible: false };
// Explicit-width overrides always take precedence over CPR probe state and heuristic inference;
// clearing the override restores `probed_*` when `explicit_width_probed` is set (false while
// pending, unanswered, or inconclusive) or heuristic inference otherwise.
let allow_infer = matches!(c.mux, Mux::None) && !c.in_screen;
let base_ew = if c.explicit_width_probed {
c.probed_explicit_width
} else {
allow_infer && cap_explicit_width_at(&c.term_name, major, minor)
};
let base_sc = if c.explicit_width_probed {
c.probed_scaled_text
} else {
allow_infer && cap_scaled_text_at(&c.term_name, major, minor)
};
if cap_apply_explicit_width(c, base_ew, base_sc) {
ch.any = true;
ch.visible = true;
}
let graphics_ok = cap_graphics_allowed(c);
let want_kitty_g = graphics_ok && (c.kitty_graphics_queried || matches!(kind, Kind::Kitty | Kind::Ghostty));
let want_sixel = graphics_ok && (c.sixel_queried || c.xt_sixel);
if c.kitty_graphics != want_kitty_g {
c.kitty_graphics = want_kitty_g;
ch.any = true;
}
if c.sixel != want_sixel {
c.sixel = want_sixel;
ch.any = true;
}
if c.force_truecolor && !matches!(c.color, ColorDepth::Mono | ColorDepth::Truecolor) {
c.color = ColorDepth::Truecolor;
ch.any = true;
ch.visible = true;
} else if c.in_screen && !c.force_truecolor && matches!(c.color, ColorDepth::Truecolor) {
c.color = ColorDepth::C256;
ch.any = true;
ch.visible = true;
} else if !c.in_screen && term_name_is_truecolor(&c.term_name) && !matches!(c.color, ColorDepth::Mono | ColorDepth::Truecolor) {
c.color = ColorDepth::Truecolor;
ch.any = true;
ch.visible = true;
}
let want_osc8 = match c.force_hyperlink {
Some(value) => value,
None => c.xt_hyperlink,
};
if c.osc8 != want_osc8 {
c.osc8 = want_osc8;
ch.any = true;
ch.visible = true;
}
let osc52_term = cap_identity_is_osc52(&c.term_name, kind);
let want_osc52 = !matches!(c.osc52_support, Support::Unsupported) && (osc52_term || c.in_screen || matches!(c.osc52_support, Support::Supported));
if c.osc52 != want_osc52 {
c.osc52 = want_osc52;
ch.any = true;
}
let known_osc = !matches!(kind, Kind::Unknown) && term_kind_supports_octants(kind);
if c.rep != known_osc {
c.rep = known_osc;
ch.any = true;
ch.visible = true;
}
if !c.glyph_override {
let want_gl: Glyphs = if known_osc {
Glyphs::Octant
} else {
Glyphs::Block
};
if c.glyphs != want_gl {
c.glyphs = want_gl;
ch.any = true;
ch.visible = true;
}
}
if c.notify_queried && matches!(c.mux, Mux::Zellij) && !matches!(c.probed_notify, NotifyProto::Osc99) {
c.notify_queried = false;
c.probed_notify = NotifyProto::None;
ch.any = true;
}
let want_notify: NotifyProto = match c.notify_override {
Some(proto) => proto,
None => if c.notify_queried {
c.probed_notify
} else if matches!(c.mux, Mux::Zellij) {
NotifyProto::None
} else {
term_name_notify_protocol(&c.term_name)
},
};
if c.notify != want_notify {
c.notify = want_notify;
ch.any = true;
}
if matches!(kind, Kind::Screen) && c.bce {
c.bce = false;
ch.any = true;
ch.visible = true;
}
if !matches!(kind, Kind::Unknown) {
let want_ecp = matches!(c.mux, Mux::Tmux | Mux::Screen) || c.in_screen || matches!(kind, Kind::Alacritty);
if c.explicit_cursor_pos != want_ecp {
c.explicit_cursor_pos = want_ecp;
ch.any = true;
ch.visible = true;
}
}
let wm = c.select_width_method();
if wm != c.width_method {
c.width_method = wm;
ch.any = true;
ch.visible = true;
}
ch
}

/// Canonical DECRPM mode applier shared by `Caps.apply_event(.Mode)` and `Caps.apply_reply_raw`.
pub(crate) fn cap_apply_mode(c: &mut Caps, mode: u32, value: u8) -> CapChange {
let mut ch = CapChange { any: false, visible: false };
if value > 4 {
return ch;
}
let supported = value == 1 || value == 2 || value == 3;
if mode == 2027 {
if c.mode_2027 != value {
c.mode_2027 = value;
ch.any = true;
}
if c.grapheme_clusters != supported {
c.grapheme_clusters = supported;
ch.any = true;
}
let wm = c.select_width_method();
if wm != c.width_method {
c.width_method = wm;
ch.any = true;
ch.visible = true;
}
} else if mode == 1004 {
if c.focus_tracking != supported {
c.focus_tracking = supported;
ch.any = true;
}
} else if mode == 1016 {
if c.sgr_pixels != supported {
c.sgr_pixels = supported;
ch.any = true;
}
} else if mode == 2004 {
if c.bracketed_paste != supported {
c.bracketed_paste = supported;
ch.any = true;
}
if !c.bracketed_paste_queried {
c.bracketed_paste_queried = true;
ch.any = true;
}
} else if mode == 2026 {
if c.sync != supported {
c.sync = supported;
ch.any = true;
}
} else if mode == 2031 {
if c.color_scheme_updates != supported {
c.color_scheme_updates = supported;
ch.any = true;
}
}
ch
}

impl Caps {
/// Updates `c` in place from an inbound terminal capability event (XTVERSION, DECRPM, KittyFlags,
/// Truecolor, or DA1). Returns `true` when a visible rendering capability (`color`, `glyphs`,
/// `osc8`, `bce`, `rep`, `width_method`, `explicit_cursor_pos`, `explicit_width`, or `scaled_text`)
/// changed. Use `apply_reply_raw` on decoder-framed XTVERSION replies when raw build strings such
/// as WezTerm dates, prerelease suffixes, or bare-integer VTE versions < 100 (which decode to
/// `(major, 0, 0)` identically to `major.0.0`) are available; `apply_event(.TermVersion)` preserves
/// an already-settled raw XTVERSION identity when `(kind, major, minor, patch)` matches.
pub fn apply_event(&mut self, ev: Event) -> bool {
let mut changed = false;
match ev {
Event::TermVersion { kind, major, minor, patch } => {
let same_settled = self.from_xtversion && !matches!(kind, Kind::Unknown) && self.kind == kind && self.ver_major == major && self.ver_minor == minor && self.ver_patch == patch;
if same_settled {
let pol = cap_reconcile_xt_policies(self, kind, major, minor);
if pol.visible {
changed = true;
}
} else {
let keep_unknown = matches!(kind, Kind::Unknown) && !self.term_name.is_empty() && matches!(term_kind_from_name(&self.term_name), Kind::Unknown);
let name_owned: Str = if keep_unknown {
self.term_name.clone()
} else {
cap_kind_canonical_name(kind)
};
let ver_owned: Str = if keep_unknown {
self.term_version.clone()
} else if matches!(kind, Kind::Unknown) || (matches!(kind, Kind::WezTerm) && major == 65535) {
Str::new()
} else {
rt::text(&[&major, &".", &minor, &".", &patch])
};
let ch = cap_apply_xtversion(self, kind, name_owned, ver_owned, None, major, minor, patch);
if ch.visible {
changed = true;
}
}
},
Event::Mode { mode, value } => {
// Non-rendering mode flags (1004/1016/2004/2026/2031) update c in place without
// marking visible rendering capabilities changed, avoiding spurious TUI redraws.
let ch = cap_apply_mode(self, mode, value);
if ch.visible {
changed = true;
}
},
Event::KittyFlags(_) => {
// Record query confirmation without overriding kitty_keyboard (which defaults true and
// is suppressed for VS Code even if VS Code later answers XTVERSION as xterm.js).
self.kitty_keyboard_queried = true;
},
Event::Truecolor => {
// GNU screen drops 24-bit SGR unless explicitly enabled; ignore XTGETTCAP truecolor inside screen.
if (!self.in_screen || self.force_truecolor) && !matches!(self.color, ColorDepth::Mono | ColorDepth::Truecolor) {
self.color = ColorDepth::Truecolor;
changed = true;
}
},
Event::DeviceAttrs => {
// Event.DeviceAttrs does not carry DA1 extension parameters; settle startup probes without
// triggering a visible rendering redraw. Parameter-4 Sixel detection lives in apply_reply_raw.
self.reply_settled = true;
self.explicit_width_probe_first_col = 0;
},
_ => {},
}
if let Some(forced) = self.force_hyperlink && self.osc8 != forced {
self.osc8 = forced;
changed = true;
}
changed
}
}

/// Parses a single complete Kitty graphics APC reply (`ESC _ G <control> ; <status> ESC \`).
/// Enforces strict Kitty reply grammar: only `i`, `p`, and `I` control keys with non-overflowing
/// base-10 `u32` values (leading zeros allowed, `i > 0`, no duplicate keys), printable ASCII
/// (`0x20..=0x7E`) in `<control>`, and status strictly `OK`, `<CODE>`, or `<CODE>:<detail>` where
/// `<CODE>` matches `[A-Z][A-Z0-9_]+` (not `OK`) and `<detail>` is valid UTF-8 free of terminal
/// hazards (C0, DEL, C1, BiDi controls, and line/paragraph separators via `sanitize.blood`).
/// Accepts frames up to 4096 bytes; when framing through `Decoder` / `InputStream`, set
/// `Decoder.Options.max_string_bytes` to at least `4096` (default `128`) and skip events with
/// `Decoder.last_overflow` set.
pub fn parse_kitty_apc_reply(frame: &[u8]) -> Option<KittyApcReply> {
if frame.len() < 7 || frame.len() as u64 > KITTY_APC_MAX_LEN {
return None;
}
if !frame.starts_with(b"\x1b_G") || !rt::bytes::ends_with(frame, b"\x1b\\") {
return None;
}
let body = &frame[3..frame.len() - 2];
let sep = rt::bytes::find_byte(body, 0, body.len() as u64, b';');
if sep == 0 || sep >= body.len() as u64 || sep + 1 >= body.len() as u64 {
return None;
}
let control = &body[..sep as usize];
for &b in control.iter() {
if b < 32 || b >= 127 {
return None;
}
}
let status_b = &body[(sep + 1) as usize..body.len()];
let status: Status = if rt::bytes::eq(status_b, b"OK") {
Status::Ok
} else {
let colon = rt::bytes::find_byte(status_b, 0, status_b.len() as u64, b':');
let code_end = colon.min(status_b.len() as u64);
if code_end < 2 || !rt::text::is_ascii_upper(status_b[0]) {
return None;
}
if rt::bytes::eq(&status_b[..code_end as usize], b"OK") {
return None;
}
for ci in 1..code_end {
let ch = status_b[ci as usize];
if !(rt::text::is_ascii_upper(ch) || ch.is_ascii_digit() || ch == b'_') {
return None;
}
}
if colon < status_b.len() as u64 {
if !cap_is_clean_text(&status_b[(colon + 1) as usize..status_b.len()]) {
return None;
}
}
Status::Error
};
let mut image_id_opt: Option<u32> = None;
let mut placement_id: Option<u32> = None;
let mut image_number: Option<u32> = None;
let mut at: u64 = 0;
while at < control.len() as u64 {
let comma = rt::bytes::find_byte(control, at, control.len() as u64, b',');
let tok = &control[at as usize..comma as usize];
if tok.len() < 3 || tok[1] != b'=' {
return None;
}
let key = tok[0];
if key != b'i' && key != b'p' && key != b'I' {
return None;
}
let Some(val) = cap_parse_dec_u32_strict(&tok[2..tok.len()]) else {
return None;
};
if key == b'i' {
if matches!(image_id_opt, Some(_)) {
return None;
}
image_id_opt = Some(val);
} else if key == b'p' {
if matches!(placement_id, Some(_)) {
return None;
}
placement_id = Some(val);
} else {
if matches!(image_number, Some(_)) {
return None;
}
image_number = Some(val);
}
if comma >= control.len() as u64 {
break;
}
if comma + 1 >= control.len() as u64 {
return None;
}
at = comma + 1;
}
let Some(image_id) = image_id_opt else {
return None;
};
if image_id == 0 {
return None;
}
Some(KittyApcReply { image_id, placement_id, image_number, status })
}

pub(crate) fn cap_apply_xtgettcap_frame(c: &mut Caps, status: u8, result: &[u8]) -> bool {
let sep_opt = rt::bytes::find_byte_opt(result, b'=');
let sep_at = sep_opt.unwrap_or(0);
let name = if matches!(sep_opt, Some(_)) {
&result[..sep_at as usize]
} else {
result
};
let value = if matches!(sep_opt, Some(_)) {
&result[(sep_at + 1) as usize..result.len()]
} else {
&b""[..]
};
let is_ms = name.len() == 4 && rt::bytes::eq_ignore_ascii_case(name, 0, 4, "4d73");
if status == b'0' {
// Negative XTGETTCAP reply must carry only the queried capability name (no '=' value).
if matches!(sep_opt, None) && is_ms && matches!(c.osc52_support, Support::Unknown) {
c.osc52_support = Support::Unsupported;
c.osc52 = false;
return true;
}
return false;
}
if is_ms {
if value.is_empty() || value.len() as u64 % 2 != 0 || !cap_is_hex_bytes(value) {
return false;
}
let mut changed = false;
if !matches!(c.osc52_support, Support::Supported) {
c.osc52_support = Support::Supported;
changed = true;
}
if !c.osc52 {
c.osc52 = true;
changed = true;
}
return changed;
}
if name.len() == 6 && rt::bytes::eq_ignore_ascii_case(name, 0, 6, "524742") {
if ti_is_rgb_val(result, 6, result.len() as u64) {
return c.apply_event(Event::Truecolor);
}
return false;
}
if name.len() == 4 && rt::bytes::eq_ignore_ascii_case(name, 0, 4, "5463") {
if ti_is_tc_val(result, 4, result.len() as u64) {
return c.apply_event(Event::Truecolor);
}
return false;
}
false
}

pub(crate) fn cap_apply_osc_frame(c: &mut Caps, body: &[u8]) -> bool {
if body.is_empty() {
return false;
}
let mut changed = false;
let mut notify_query: NotifyProto = NotifyProto::None;
if ti_prefix(body, 0, body.len() as u64, "99;") {
let p99 = &body[3..body.len()];
let semi = rt::bytes::find_byte(p99, 0, p99.len() as u64, b';');
if semi < p99.len() as u64 {
let meta = &p99[..semi as usize];
let payload = &p99[(semi + 1) as usize..p99.len()];
let mut has_id = false;
let mut has_query = false;
let mut m_at: u64 = 0;
while m_at <= meta.len() as u64 {
let m_end = rt::bytes::find_byte(meta, m_at, meta.len() as u64, b':');
let tok = &meta[m_at as usize..m_end as usize];
if tok.len() == 2 + CAP_NOTIFY_QUERY_ID.len() && rt::bytes::eq_ignore_ascii_case(tok, 0, 2, "i=") && rt::bytes::eq_ignore_ascii_case(tok, 2, tok.len() as u64, CAP_NOTIFY_QUERY_ID) {
has_id = true;
} else if rt::bytes::eq_ignore_ascii_case(tok, 0, tok.len() as u64, "p=?") {
has_query = true;
}
if m_end >= meta.len() as u64 {
break;
}
m_at = m_end + 1;
}
let mut has_title = false;
if has_id && has_query {
let mut pl_at: u64 = 0;
while pl_at <= payload.len() as u64 {
let pl_end = rt::bytes::find_byte(payload, pl_at, payload.len() as u64, b':');
let entry = &payload[pl_at as usize..pl_end as usize];
if entry.len() >= 2 && rt::bytes::eq_ignore_ascii_case(entry, 0, 2, "p=") {
let vals = &entry[2..entry.len()];
let mut v_at: u64 = 0;
while v_at <= vals.len() as u64 {
let v_end = rt::bytes::find_byte(vals, v_at, vals.len() as u64, b',');
let item = &vals[v_at as usize..v_end as usize];
if rt::bytes::eq_ignore_ascii_case(item, 0, item.len() as u64, "title") {
has_title = true;
break;
}
if v_end >= vals.len() as u64 {
break;
}
v_at = v_end + 1;
}
}
if has_title || pl_end >= payload.len() as u64 {
break;
}
pl_at = pl_end + 1;
}
}
if has_id && has_query && has_title {
notify_query = NotifyProto::Osc99;
}
}
} else if ti_prefix(body, 0, body.len() as u64, "1337;Capabilities=") {
if cap_features_has_code_bytes(&body[18..body.len()], b"No") {
notify_query = NotifyProto::Osc9;
}
} else if ti_prefix(body, 0, body.len() as u64, "7501;") {
let mut start: u64 = 5;
let mut stop = rt::bytes::find_byte(body, start, body.len() as u64, b':');
while start < stop && body[start as usize] == b' ' {
start += 1;
}
while stop > start && body[(stop - 1) as usize] == b' ' {
stop -= 1;
}
if stop > start && rt::bytes::eq(&body[start as usize..stop as usize], b"?") {
if !c.program_status {
c.program_status = true;
changed = true;
}
}
}
// Zellij only accepts OSC 99 notification queries, and confirmed OSC 99 keeps precedence over OSC 9.
// Record probed_notify even while notify_override is active so clearing the override restores it.
let record_notify = !matches!(notify_query, NotifyProto::None) && (!matches!(c.mux, Mux::Zellij) || matches!(notify_query, NotifyProto::Osc99)) && !(c.notify_queried && matches!(c.probed_notify, NotifyProto::Osc99) && !matches!(notify_query, NotifyProto::Osc99));
if record_notify {
if !c.notify_queried {
c.notify_queried = true;
changed = true;
}
if c.probed_notify != notify_query {
c.probed_notify = notify_query;
changed = true;
}
if matches!(c.notify_override, None) && c.notify != notify_query {
c.notify = notify_query;
changed = true;
}
}
changed
}

pub(crate) fn cap_apply_csi_frame(c: &mut Caps, private: bool, params: &[u8], fin: u8) -> bool {
let mut changed = false;
if private && fin == b'c' {
// Validate full DA1 decimal parameter list (rejecting missing interior fields) before settling.
let mut da_valid = !params.is_empty();
let mut has_sixel_ext = false;
let mut p_at: u64 = 0;
let mut p_idx: u64 = 0;
while da_valid && p_at <= params.len() as u64 {
let p_end = rt::bytes::find_byte(params, p_at, params.len() as u64, b';');
let seg = &params[p_at as usize..p_end as usize];
if seg.is_empty() {
if p_idx == 0 || p_end < params.len() as u64 {
da_valid = false;
break;
}
} else {
let Some(val) = cap_parse_dec_u32_strict(seg) else {
da_valid = false;
break;
};
// Parameter 0 is the DA1 device class (e.g. 4 = VT132); extension 4 indicates Sixel.
if p_idx > 0 && val == 4 {
has_sixel_ext = true;
}
}
if p_end >= params.len() as u64 {
break;
}
p_at = p_end + 1;
p_idx += 1;
}
if da_valid {
if has_sixel_ext && cap_graphics_allowed(c) {
if !c.sixel_queried {
c.sixel_queried = true;
changed = true;
}
if !c.sixel {
c.sixel = true;
changed = true;
}
}
if !c.reply_settled {
c.reply_settled = true;
changed = true;
}
if c.explicit_width_probe_first_col != 0 {
c.explicit_width_probe_first_col = 0;
changed = true;
}
}
} else if private && fin == b'y' {
if params.is_empty() || params[params.len() - 1] != b'$' {
return false;
}
let plen = params.len() as u64 - 1;
let pos = rt::bytes::find_byte(params, 0, plen, b';');
if pos < plen {
let mode_o = cap_parse_dec_u32_strict(&params[..pos as usize]);
let val_o = cap_parse_dec_u32_strict(&params[(pos + 1) as usize..plen as usize]);
if let Some(mode) = mode_o && let Some(val_u32) = val_o {
let val: u8 = if val_u32 > 255 {
255
} else {
val_u32 as u8
};
let ch = cap_apply_mode(c, mode, val);
if ch.any {
changed = true;
}
}
}
} else if private && fin == b'S' {
// XTSMGRAPHICS Sixel geometry reply: CSI ? 2 ; 0 ; width ; height S.
let mut s_fields: [u32; 4] = [0, 0, 0, 0];
let mut s_count: u64 = 0;
let mut s_ok = true;
let mut s_at: u64 = 0;
while s_at <= params.len() as u64 {
let s_end = rt::bytes::find_byte(params, s_at, params.len() as u64, b';');
if s_count < 4 {
if let Some(val) = cap_parse_dec_u32_strict(&params[s_at as usize..s_end as usize]) {
s_fields[s_count as usize] = val;
} else {
s_ok = false;
break;
}
}
s_count += 1;
if s_end >= params.len() as u64 {
break;
}
s_at = s_end + 1;
}
if s_ok && s_count == 4 && s_fields[0] == 2 && s_fields[1] == 0 && s_fields[2] > 0 && s_fields[3] > 0 && cap_graphics_allowed(c) {
if !c.sixel_queried {
c.sixel_queried = true;
changed = true;
}
if !c.sixel {
c.sixel = true;
changed = true;
}
}
} else if private && fin == b'u' {
if matches!(cap_parse_dec_u32_strict(params), Some(_)) {
if !c.kitty_keyboard_queried {
c.kitty_keyboard_queried = true;
changed = true;
}
}
} else if !private && fin == b'R' {
let pos = rt::bytes::find_byte(params, 0, params.len() as u64, b';');
if pos < params.len() as u64 {
let row_o = cap_parse_dec_u32_strict(&params[..pos as usize]);
let col_o = cap_parse_dec_u32_strict(&params[(pos + 1) as usize..params.len()]);
if let Some(row) = row_o && let Some(col) = col_o && row >= 1 && row <= 65535 && col >= 1 && col <= 65535 {
if !c.reply_settled {
if !c.cpr_startup_seen {
c.cpr_startup_seen = true;
changed = true;
} else if row == 2 && col <= 3 {
if c.explicit_width_probe_first_col == 0 {
c.explicit_width_probe_first_col = col as u16;
changed = true;
} else {
let first = c.explicit_width_probe_first_col;
c.explicit_width_probe_first_col = 0;
let _ = c.apply_explicit_width_cpr(first, col as u16);
changed = true;
}
}
}
}
}
}
changed
}

impl Caps {
/// Applies one complete, decoder-delimited terminal reply frame (`XTVERSION`, `DA1`/Sixel,
/// `XTSMGRAPHICS`, `DECRPM`, `XTGETTCAP`, `CPR` explicit-width probes, Kitty graphics `APC`,
/// `OSC 99`/`1337`/`7501`, or Kitty keyboard flags) to `c`; returns `true` when any field changed.
/// `frame` must start at byte 0 with `ESC` and end cleanly at its terminator with no leading,
/// trailing, or concatenated bytes. Prefer [[Caps.apply_decoded]] when consuming `Decoder` /
/// `InputStream` output: callers invoking `apply_reply_raw` directly must gate on reply/`.Unknown`
/// events (excluding `.Key` and `.Paste`), `!d.last_overflow`, matching `d.last_raw_protocol`, and
/// `d.last_is_cpr` for non-private `CSI ... R`, and raise `Decoder.Options.max_string_bytes` (for
/// example to `4096`) to retain control-string replies longer than the 128-byte default.
pub fn apply_reply_raw(&mut self, frame: &[u8]) -> bool {
let n = frame.len() as u64;
if n < 3 || frame[0] != 27 {
return false;
}
let mut changed = false;
let lead = frame[1];
if lead == b'P' {
if n < 4 || frame[(n - 2) as usize] != 27 || frame[(n - 1) as usize] != b'\\' {
return false;
}
let body = &frame[2..(n - 2) as usize];
if !cap_is_clean_text(body) {
return false;
}
if ti_prefix(body, 0, body.len() as u64, ">|") {
let xt_body = &body[2..body.len()];
let Some(parsed) = cap_parse_xtversion_clean(xt_body) else {
return false;
};
let name_b = &xt_body[..parsed.name_end as usize];
let ver_b = &xt_body[parsed.ver_start as usize..parsed.ver_end as usize];
let name_lim = rt::bytes::utf8_safe_prefix_len(name_b, CAP_MAX_TERM_NAME);
let ver_lim = rt::bytes::utf8_safe_prefix_len(ver_b, CAP_MAX_TERM_VERSION);
let name_s = bytes_to_str(&name_b[..name_lim as usize]).unwrap_or_default();
let ver_s = bytes_to_str(&ver_b[..ver_lim as usize]).unwrap_or_default();
let ch = cap_apply_xtversion(self, parsed.kind, name_s, ver_s, Some(ver_b), parsed.major, parsed.minor, parsed.patch);
if ch.any {
changed = true;
}
} else if body.len() >= 3 && (body[0] == b'1' || body[0] == b'0') && body[1] == b'+' && body[2] == b'r' {
if cap_apply_xtgettcap_frame(self, body[0], &body[3..body.len()]) {
changed = true;
}
}
} else if lead == b'_' {
if frame[2] != b'G' {
return false;
}
let Some(reply) = parse_kitty_apc_reply(frame) else {
return false;
};
if reply.image_id == KITTY_GRAPHICS_PROBE_ID && reply.status == Status::Ok && cap_graphics_allowed(self) {
if !self.kitty_graphics_queried {
self.kitty_graphics_queried = true;
changed = true;
}
if !self.kitty_graphics {
self.kitty_graphics = true;
changed = true;
}
}
} else if lead == b']' {
let body_end: u64 = if frame[(n - 1) as usize] == 7 {
n - 1
} else if n >= 4 && frame[(n - 2) as usize] == 27 && frame[(n - 1) as usize] == b'\\' {
n - 2
} else {
return false;
};
let body = &frame[2..body_end as usize];
if !cap_is_clean_text(body) {
return false;
}
if cap_apply_osc_frame(self, body) {
changed = true;
}
} else if lead == b'[' {
let fin = frame[(n - 1) as usize];
if fin < 64 || fin > 126 {
return false;
}
for i in 2..(n - 1) {
let b = frame[i as usize];
if b < 32 || b >= 64 {
return false;
}
}
let private = n > 3 && frame[2] == b'?';
let start: u64 = if private {
3
} else {
2
};
if cap_apply_csi_frame(self, private, &frame[start as usize..(n - 1) as usize], fin) {
changed = true;
}
} else {
return false;
}
if !cap_graphics_allowed(self) {
if self.kitty_graphics {
self.kitty_graphics = false;
changed = true;
}
if self.sixel {
self.sixel = false;
changed = true;
}
}
if let Some(proto) = self.notify_override && self.notify != proto {
self.notify = proto;
changed = true;
}
if let Some(forced) = self.force_hyperlink && self.osc8 != forced {
self.osc8 = forced;
changed = true;
}
let cur_ew = self.explicit_width;
let cur_sc = self.scaled_text;
if cap_apply_explicit_width(self, cur_ew, cur_sc) {
changed = true;
}
changed
}
}

impl Caps {
/// Applies one complete, non-overflowed terminal reply event produced by `Decoder` / `InputStream`
/// to `c`; returns `true` when any field changed (same contract as [[Caps.apply_reply_raw]]).
/// `input` must be the same uncompacted (or `decoder_compact`-rebased) slice `ev` came from, before
/// compaction drops `d.last_span`.
///
/// Returns `false` without modifying `c` for `Event.None`, non-reply events (including `Event.Key`
/// such as modified F3 `CSI 1;2R`, and `Event.Paste`), events with `d.last_overflow` set,
/// out-of-bounds or empty `d.last_span`, `d.last_raw_protocol` outside `Csi`/`Osc`/`Dcs`/`Apc` or
/// mismatching the frame introducer byte, and non-private `CSI ... R` frames without
/// `d.last_is_cpr`.
pub fn apply_decoded(&mut self, d: Decoder, ev: Event, input: &[u8]) -> bool {
if d.last_overflow {
return false;
}
if !matches!(ev, Event::TermVersion { .. } | Event::Mode { .. } | Event::KittyFlags(_) | Event::Truecolor | Event::DeviceAttrs | Event::Unknown(_)) {
return false;
}
let want_lead: u8 = match d.last_raw_protocol {
Some(RawProtocol::Csi) => b'[',
Some(RawProtocol::Osc) => b']',
Some(RawProtocol::Dcs) => b'P',
Some(RawProtocol::Apc) => b'_',
_ => return false,
};
let off = d.last_span.off as u64;
let len = d.last_span.len as u64;
if off > input.len() as u64 || len > input.len() as u64 - off || len < 3 {
return false;
}
let frame = &input[off as usize..(off + len) as usize];
if frame[0] != 27 || frame[1] != want_lead {
return false;
}
if want_lead == b'[' && frame[2] != b'?' && frame[(len - 1) as usize] == b'R' && !d.last_is_cpr {
return false;
}
self.apply_reply_raw(frame)
}
}
