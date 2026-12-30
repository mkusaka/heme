//! `pkg/terminal/color_caps.blood`.
use crate::*;

/// Known terminal emulators and multiplexers classified from XTVERSION or environment variables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
Unknown,
Ghostty,
Libghostty,
Kitty,
WezTerm,
Foot,
ITerm2,
Tmux,
Screen,
Zellij,
Alacritty,
Vte,
XTerm,
XTermJs,
VSCode,
WindowsTerminal,
AppleTerminal,
Konsole,
Rxvt,
}
rt::shown_piece!(Kind);
impl std::fmt::Display for Kind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Kind::Unknown => f.write_str("Kind.Unknown"),
Kind::Ghostty => f.write_str("Kind.Ghostty"),
Kind::Libghostty => f.write_str("Kind.Libghostty"),
Kind::Kitty => f.write_str("Kind.Kitty"),
Kind::WezTerm => f.write_str("Kind.WezTerm"),
Kind::Foot => f.write_str("Kind.Foot"),
Kind::ITerm2 => f.write_str("Kind.ITerm2"),
Kind::Tmux => f.write_str("Kind.Tmux"),
Kind::Screen => f.write_str("Kind.Screen"),
Kind::Zellij => f.write_str("Kind.Zellij"),
Kind::Alacritty => f.write_str("Kind.Alacritty"),
Kind::Vte => f.write_str("Kind.Vte"),
Kind::XTerm => f.write_str("Kind.XTerm"),
Kind::XTermJs => f.write_str("Kind.XTermJs"),
Kind::VSCode => f.write_str("Kind.VSCode"),
Kind::WindowsTerminal => f.write_str("Kind.WindowsTerminal"),
Kind::AppleTerminal => f.write_str("Kind.AppleTerminal"),
Kind::Konsole => f.write_str("Kind.Konsole"),
Kind::Rxvt => f.write_str("Kind.Rxvt"),
}
}
}

/// Outer terminal multiplexer wrapping the PTY, used for DCS passthrough and quirk selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mux {
None,
Tmux,
Screen,
Zellij,
}
rt::shown_piece!(Mux);
impl std::fmt::Display for Mux {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Mux::None => f.write_str("Mux.None"),
Mux::Tmux => f.write_str("Mux.Tmux"),
Mux::Screen => f.write_str("Mux.Screen"),
Mux::Zellij => f.write_str("Mux.Zellij"),
}
}
}

/// Desktop notification wire protocol supported by the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyProto {
None,
Osc9,
Osc777,
Osc99,
}
rt::shown_piece!(NotifyProto);
impl std::fmt::Display for NotifyProto {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
NotifyProto::None => f.write_str("NotifyProto.None"),
NotifyProto::Osc9 => f.write_str("NotifyProto.Osc9"),
NotifyProto::Osc777 => f.write_str("NotifyProto.Osc777"),
NotifyProto::Osc99 => f.write_str("NotifyProto.Osc99"),
}
}
}

/// Tri-state capability answer from a direct terminal query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
Unknown,
Supported,
Unsupported,
}
rt::shown_piece!(Support);
impl std::fmt::Display for Support {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Support::Unknown => f.write_str("Support.Unknown"),
Support::Supported => f.write_str("Support.Supported"),
Support::Unsupported => f.write_str("Support.Unsupported"),
}
}
}

/// Image rendering protocol requested or resolved for the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageProtocol {
Auto,
Kitty,
Sixel,
Blocks,
}
rt::shown_piece!(ImageProtocol);
impl std::fmt::Display for ImageProtocol {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ImageProtocol::Auto => f.write_str("ImageProtocol.Auto"),
ImageProtocol::Kitty => f.write_str("ImageProtocol.Kitty"),
ImageProtocol::Sixel => f.write_str("ImageProtocol.Sixel"),
ImageProtocol::Blocks => f.write_str("ImageProtocol.Blocks"),
}
}
}

/// Synchronized output (DEC mode 2026) bracketing policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOutputMode {
Auto,
Always,
Never,
}
rt::shown_piece!(SyncOutputMode);
impl std::fmt::Display for SyncOutputMode {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SyncOutputMode::Auto => f.write_str("SyncOutputMode.Auto"),
SyncOutputMode::Always => f.write_str("SyncOutputMode.Always"),
SyncOutputMode::Never => f.write_str("SyncOutputMode.Never"),
}
}
}

/// Frame content hint for `Caps.should_sync_output`; tmux skips DEC 2026 bracketing on Sixel frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncFrame {
Plain,
Sixel,
}
rt::shown_piece!(SyncFrame);
impl std::fmt::Display for SyncFrame {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SyncFrame::Plain => f.write_str("SyncFrame.Plain"),
SyncFrame::Sixel => f.write_str("SyncFrame.Sixel"),
}
}
}

/// Parses a terminal emulator name (from XTVERSION or `TERM_PROGRAM`, ASCII case-insensitive).
pub fn term_kind_from_name(name: &str) -> Kind {
let bytes = name.as_bytes();
cap_term_kind_from_bytes(bytes)
}

pub(crate) fn cap_term_kind_from_bytes(name: &[u8]) -> Kind {
let n = name.len() as u64;
match n {
3 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "vte") {
Kind::Vte
} else {
Kind::Unknown
},
4 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "foot") {
Kind::Foot
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "tmux") {
Kind::Tmux
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "rxvt") {
Kind::Rxvt
} else {
Kind::Unknown
},
5 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "kitty") {
Kind::Kitty
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "xterm") {
Kind::XTerm
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "urxvt") {
Kind::Rxvt
} else {
Kind::Unknown
},
6 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "iterm2") {
Kind::ITerm2
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "screen") {
Kind::Screen
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "zellij") {
Kind::Zellij
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "vscode") {
Kind::VSCode
} else {
Kind::Unknown
},
7 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "ghostty") {
Kind::Ghostty
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "wezterm") {
Kind::WezTerm
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "konsole") {
Kind::Konsole
} else {
Kind::Unknown
},
8 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "xterm.js") {
Kind::XTermJs
} else {
Kind::Unknown
},
9 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "iterm.app") {
Kind::ITerm2
} else if rt::bytes::eq_ignore_ascii_case(name, 0, n, "alacritty") {
Kind::Alacritty
} else {
Kind::Unknown
},
10 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "libghostty") {
Kind::Libghostty
} else {
Kind::Unknown
},
14 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "apple_terminal") {
Kind::AppleTerminal
} else {
Kind::Unknown
},
16 => if rt::bytes::eq_ignore_ascii_case(name, 0, n, "windows_terminal") || rt::bytes::eq_ignore_ascii_case(name, 0, n, "windows terminal") {
Kind::WindowsTerminal
} else {
Kind::Unknown
},
_ => Kind::Unknown,
}
}

/// Whether `kind` renders Unicode 16 octants, OSC 8 links, OSC 52 clipboard, and REP reliably.
pub fn term_kind_supports_octants(kind: Kind) -> bool {
matches!(kind, Kind::Ghostty) || matches!(kind, Kind::Libghostty) || matches!(kind, Kind::Kitty) || matches!(kind, Kind::WezTerm)
}

/// Default desktop notification wire protocol supported by `kind`.
pub fn term_kind_notify(kind: Kind) -> NotifyProto {
match kind {
Kind::Kitty | Kind::Foot => NotifyProto::Osc99,
Kind::Ghostty | Kind::Libghostty | Kind::WezTerm | Kind::WindowsTerminal | Kind::Vte | Kind::Rxvt => NotifyProto::Osc777,
Kind::ITerm2 | Kind::AppleTerminal => NotifyProto::Osc9,
_ => NotifyProto::None,
}
}

pub(crate) fn cap_parse_u16_bytes_at(bytes: &[u8], at: &mut u64) -> Option<u16> {
let n = bytes.len() as u64;
let start = *at;
let mut acc: u64 = 0;
while *at < n {
let b = bytes[*at as usize];
if b < 48 || b > 57 {
break;
}
if acc < 65535 {
acc = acc * 10 + (b - 48) as u64;
if acc > 65535 {
acc = 65535;
}
}
*at += 1;
}
if *at == start {
None
} else {
Some(acc as u16)
}
}

pub(crate) fn cap_parse_version_triple_bytes(bytes: &[u8]) -> (u16, u16, u16) {
let mut at: u64 = if ti_prefix(bytes, 0, bytes.len() as u64, "next-") {
5
} else {
0
};
let maj: u16 = match cap_parse_u16_bytes_at(bytes, &mut at) {
Some(value) => value,
None => return (0, 0, 0),
};
let mut min: u16 = 0;
let mut pat: u16 = 0;
if at < bytes.len() as u64 && bytes[at as usize] == b'.' {
at += 1;
if let Some(value) = cap_parse_u16_bytes_at(bytes, &mut at) {
min = value;
}
if at < bytes.len() as u64 && bytes[at as usize] == b'.' {
at += 1;
if let Some(value) = cap_parse_u16_bytes_at(bytes, &mut at) {
pat = value;
}
}
}
(maj, min, pat)
}

/// Parses `[next-]major[.minor[.patch]]` from a version string, ignoring trailing suffixes such as `a` or `-rc`.
/// Rejects unrelated prefixes like `openbsd-7.8`.
pub fn parse_version_triple(s: &str) -> (u16, u16, u16) {
let bytes = s.as_bytes();
cap_parse_version_triple_bytes(bytes)
}

/// Whether Ghostty version `(major, minor)` uses wide grapheme widths (Ghostty >= 1.3 or `libghostty`).
pub fn ghostty_wide_graphemes(kind: Kind, major: u16, minor: u16) -> bool {
matches!(kind, Kind::Libghostty) || (matches!(kind, Kind::Ghostty) && (major > 1 || (major == 1 && minor >= 3)))
}

/// Whether tmux version `(major, minor)` clusters VS16/keycap/ZWJ/emoji-modifier sequences (>= 3.6).
pub fn tmux_supports_graphemes(major: u16, minor: u16) -> bool {
major > 3 || (major == 3 && minor >= 6)
}

/// Snapshot of environment variables consulted by `caps_from_term_env`.
#[derive(Clone, Debug)]
pub struct Env {
pub term_name: Str,
pub colorterm: Str,
pub glyph: Option<Str>,
pub program: Option<Str>,
pub program_version: Option<Str>,
pub no_color: bool,
pub has_tmux: bool,
pub has_sty: bool,
pub has_zellij: bool,
pub has_wt_session: bool,
pub remote: bool,
pub has_vhs: bool,
pub has_vte: bool,
pub has_xterm: bool,
pub has_konsole: bool,
pub has_termux: bool,
pub has_alacritty: bool,
pub force_hyperlink: Option<bool>,
pub force_truecolor: bool,
pub force_width: Option<heme_ui_tokens::WidthMethod>,
/// Explicit width override from `OPENTUI_FORCE_EXPLICIT_WIDTH`.
pub force_explicit_width: Option<bool>,
/// Raw `OPENTUI_GRAPHICS` value.
pub graphics: Option<Str>,
/// Raw `OPENTUI_IMAGE_PROTOCOL` value (`auto`, `kitty`, `sixel`, `blocks`; unknown values default to `.Auto`).
pub image_protocol: Option<Str>,
/// Raw `OPENTUI_NOTIFICATION_PROTOCOL` value.
pub notification_protocol: Option<Str>,
/// Raw `OPENTUI_NOTIFICATIONS` value.
pub notifications: Option<Str>,
/// Raw `TERM_FEATURES` value.
pub term_features: Option<Str>,
/// Raw `VTE_VERSION` value (used for the VTE >= 0.52.2 hyperlink check).
pub vte_version: Option<Str>,
}

/// Sentinel for `Caps.mode_2027` before any valid DECRPM 2027 reply (0..=4) is received.
pub(crate) const MODE_2027_UNKNOWN: u8 = 255;

/// Terminal capability snapshot. Owns `term_name` and `term_version` strings (not `Copy`; clone explicitly).
#[derive(Clone, Debug)]
pub struct Caps {
pub color: ColorDepth,
pub glyphs: Glyphs,
pub glyph_override: bool,
pub osc8: bool,
pub osc52: bool,
/// REP repeats the last printed character: true for terminals XTVERSION or
/// `TERM_PROGRAM` names that are known to (Ghostty, kitty, WezTerm).
pub rep: bool,
/// An erase fills with the pen's background. GNU screen erases to the default background
/// unless told otherwise, so a `screen` terminal turns it off.
pub bce: bool,
/// The terminal reports DEC 2027 (grapheme clusters) set or settable (1, 2, or 3).
pub grapheme_clusters: bool,
/// Active multiplexer wrapping the terminal.
pub mux: Mux,
/// Classified terminal identity (from XTVERSION when `from_xtversion` is true, else env).
pub kind: Kind,
pub ver_major: u16,
pub ver_minor: u16,
pub ver_patch: u16,
/// True when `kind` / `ver_*` came from an XTVERSION reply rather than inherited env vars.
pub from_xtversion: bool,
/// True when running under SSH or mosh (inherited local terminal env vars are untrusted).
pub remote: bool,
/// True when running inside GNU screen. `caps_from_env`, `caps_from_term_env`, and XTVERSION
/// handling keep this true even when `force_truecolor` is set; `force_truecolor` and
/// `Look.block_truecolor` (`in_screen && !force_truecolor`) control the 24-bit color override.
/// `Screen.new` seeds `Screen.caps.in_screen` from `Look.block_truecolor` (which `look_from_caps`
/// clears when `force_truecolor` is set), whereas `Screen.from_caps` preserves the full `Caps`.
pub in_screen: bool,
/// True when `STY` or `ZELLIJ` was present in the local environment alongside `TMUX`.
pub env_tmux_inner: bool,
/// True when `TERM`/`VTE`/`XTERM`/`VHS`/`TERMUX`/`ALACRITTY` hint at `wcwidth` layout.
pub env_wcwidth_hint: bool,
/// True when `TERM` or env hints at `unicode` grapheme clustering without DECRPM 2027.
pub env_grapheme_hint: bool,
/// Whether Kitty keyboard protocol should be pushed (disabled for VS Code's terminal).
pub kitty_keyboard: bool,
/// Whether the encoder should emit explicit cursor placement after non-ASCII glyphs.
pub explicit_cursor_pos: bool,
/// Last DECRPM 2027 reply value (0..4), or `MODE_2027_UNKNOWN` (255) when unheard.
pub mode_2027: u8,
/// Explicit override for `width_method` (from `BLOOD_TERM_*` or `OPENTUI_FORCE_*`).
pub force_width: Option<heme_ui_tokens::WidthMethod>,
/// Active grapheme-cluster width calculation model.
pub width_method: heme_ui_tokens::WidthMethod,
/// Preferred desktop notification protocol.
pub notify: NotifyProto,
/// True when truecolor was explicitly forced (allows 24-bit color inside GNU screen).
pub force_truecolor: bool,
/// Explicit override for `osc8` hyperlinks (from `FORCE_HYPERLINK`).
pub force_hyperlink: Option<bool>,
/// OSC 66 explicit-width text support was detected or forced.
pub explicit_width: bool,
/// Scaled text (OSC 66 `s=2`) support was detected.
pub scaled_text: bool,
/// SGR pixel-coordinate mouse mode (DEC 1016) was reported.
pub sgr_pixels: bool,
/// Kitty graphics protocol support was detected or inferred.
pub kitty_graphics: bool,
/// Sixel graphics support was detected or inferred.
pub sixel: bool,
/// Synchronized output (DEC 2026) is supported.
pub sync: bool,
/// Bracketed paste mode is available or assumed.
pub bracketed_paste: bool,
/// Focus reporting is available or assumed.
pub focus_tracking: bool,
/// Color-scheme update notifications (DEC 2031) are supported.
pub color_scheme_updates: bool,
/// The terminal answered the OSC 7501 program status query.
pub program_status: bool,
/// Result of the XTGETTCAP `Ms` clipboard query.
pub osc52_support: Support,
/// Image protocol selected by override or auto-detection.
pub image_protocol: ImageProtocol,
/// Graphics queries are disabled by `OPENTUI_GRAPHICS`.
pub graphics_disabled: bool,
/// The Kitty graphics query received a matching `OK` reply (survives XTVERSION identity resets).
pub kitty_graphics_queried: bool,
/// Sixel support was directly confirmed by DA1 parameter 4 or XTSMGRAPHICS (survives XTVERSION resets).
pub sixel_queried: bool,
/// The startup probe batch reached its DA1 sentinel.
pub reply_settled: bool,
/// Terminal name retained from an XTVERSION reply or environment identity (capped at 64 bytes).
pub term_name: Str,
/// Terminal version retained from an XTVERSION reply or environment identity (capped at 64 bytes).
pub term_version: Str,
/// Synchronized-output bracketing policy.
pub sync_mode: SyncOutputMode,
/// Explicit notification protocol override from the environment (`.Some(.None)` disables notifications).
pub notify_override: Option<NotifyProto>,
/// Explicit-width override from `OPENTUI_FORCE_EXPLICIT_WIDTH` (`.Some(false)` suppresses, `.Some(true)` forces).
pub force_explicit_width: Option<bool>,
/// An OSC 66 CPR probe pair was sent or produced a conclusive result, suppressing version-based
/// inference; `probed_explicit_width` and `probed_scaled_text` record the outcome once received.
/// DA1 settlement does not clear this flag, so an unanswered or inconclusive probe remains
/// indistinguishable from `(1, 1)` and permanently suppresses version-based inference.
pub explicit_width_probed: bool,
/// Bracketed paste (DEC 2004) received an explicit DECRPM reply.
pub bracketed_paste_queried: bool,
/// Notification protocol received an explicit OSC 99 / 1337 query reply.
pub notify_queried: bool,
/// Kitty keyboard flags received an explicit `CSI ? ... u` reply.
pub kitty_keyboard_queried: bool,
/// The startup cursor report was consumed before OSC 66 probe reports.
pub cpr_startup_seen: bool,
/// First row-2 column of the two-probe OSC 66 CPR pair.
pub explicit_width_probe_first_col: u16,
/// Unforced OSC 8 hyperlink result inferred by the latest XTVERSION identity.
pub xt_hyperlink: bool,
/// Unforced Sixel result inferred by the latest XTVERSION identity (Foot / WezTerm).
pub xt_sixel: bool,
/// Measured OSC 66 explicit-width result from a CPR probe pair (`false` until a conclusive pair completes).
pub probed_explicit_width: bool,
/// Measured OSC 66 scaled-text result from a CPR probe pair (`false` until a conclusive pair completes).
pub probed_scaled_text: bool,
/// Measured notification protocol from an OSC 99 / 1337 reply (valid when `notify_queried`).
pub probed_notify: NotifyProto,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum CapOverrideMode {
Lenient,
Strict,
}

/// Parses an environment boolean override. `Lenient` (`FORCE_HYPERLINK`) treats any value other
/// than `0`/`false`/`off` as `.Some(true)`; `Strict` (`OPENTUI_FORCE_EXPLICIT_WIDTH`) accepts
/// only `is_override_enabled` / `is_override_disabled` and returns `.None` for unrecognized values.
pub(crate) fn cap_parse_override(val: &Option<Str>, mode: CapOverrideMode) -> Option<bool> {
match val {
None => None,
Some(value) => match mode {
CapOverrideMode::Lenient => {
if value == "0" || value.eq_ignore_ascii_case("false") || value.eq_ignore_ascii_case("off") {
Some(false)
} else {
Some(true)
}
},
CapOverrideMode::Strict => {
if is_override_disabled(value) {
Some(false)
} else if is_override_enabled(value) {
Some(true)
} else {
None
}
},
},
}
}

pub(crate) fn cap_is_true_flag(val: &Option<Str>) -> bool {
match val {
Some(value) => value == "1" || value.eq_ignore_ascii_case("true"),
None => false,
}
}

pub(crate) fn cap_graphics_allowed(c: &Caps) -> bool {
!c.graphics_disabled && matches!(c.mux, Mux::None) && !c.in_screen
}

pub(crate) fn cap_kind_width_class(c: &Caps) -> u8 {
// 0 = unknown, 1 = wcwidth, 2 = graphemes, 3 = ghostty
if c.from_xtversion {
if ghostty_wide_graphemes(c.kind, c.ver_major, c.ver_minor) {
3
} else if matches!(c.kind, Kind::Kitty) || matches!(c.kind, Kind::ITerm2) {
2
} else if matches!(c.kind, Kind::XTerm) || matches!(c.kind, Kind::Vte) || matches!(c.kind, Kind::XTermJs) || matches!(c.kind, Kind::Alacritty) || matches!(c.kind, Kind::Rxvt) {
1
} else {
0
}
} else if ghostty_wide_graphemes(c.kind, c.ver_major, c.ver_minor) && !c.remote {
3
} else if c.env_grapheme_hint {
2
} else if c.env_wcwidth_hint || matches!(c.kind, Kind::VSCode) || matches!(c.kind, Kind::AppleTerminal) {
1
} else {
0
}
}

pub(crate) fn cap_contains_ignore_ascii(hay: &[u8], needle: &str) -> bool {
let nb = needle.as_bytes();
let nlen = nb.len() as u64;
if nlen == 0 {
return true;
}
if (hay.len() as u64) < nlen {
return false;
}
let last = hay.len() as u64 - nlen;
for start in 0..=last {
if rt::bytes::eq_ignore_ascii_case(hay, start, start + nlen, needle) {
return true;
}
}
false
}

pub(crate) fn cap_str_starts_ignore(s: &str, prefix: &str) -> bool {
let sb = s.as_bytes();
let pb = prefix.as_bytes();
sb.len() >= pb.len() && rt::bytes::eq_ignore_ascii_case(sb, 0, pb.len() as u64, prefix)
}

/// Whether an untrimmed environment capability override means an explicit disable
/// (`0`, `false`, `off`, or `none`, ASCII case-insensitive).
pub(crate) fn is_override_disabled(value: &str) -> bool {
value == "0" || value.eq_ignore_ascii_case("false") || value.eq_ignore_ascii_case("off") || value.eq_ignore_ascii_case("none")
}

/// Whether an untrimmed environment capability override means an explicit enable
/// (`1`, `true`, or `on`, ASCII case-insensitive).
pub(crate) fn is_override_enabled(value: &str) -> bool {
value == "1" || value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("on")
}

pub(crate) fn cap_name_is_foot(value: &str) -> bool {
value.eq_ignore_ascii_case("foot") || cap_str_starts_ignore(value, "foot-")
}

pub(crate) fn cap_name_is_screen(value: &str) -> bool {
value.eq_ignore_ascii_case("screen") || cap_str_starts_ignore(value, "screen-") || cap_str_starts_ignore(value, "screen.")
}

pub(crate) fn cap_name_is_rio(value: &str) -> bool {
value.eq_ignore_ascii_case("rio") || cap_str_starts_ignore(value, "rio-")
}

pub(crate) fn cap_is_extra_osc_host(name: &str) -> bool {
name.eq_ignore_ascii_case("mintty") || name.eq_ignore_ascii_case("vscode") || name.eq_ignore_ascii_case("zed") || name.eq_ignore_ascii_case("windows terminal") || name.eq_ignore_ascii_case("windows_terminal")
}

/// Whether terminal name `value` is known to support OSC 8 hyperlinks.
pub(crate) fn term_name_is_hyperlink(value: &str) -> bool {
let bytes = value.as_bytes();
cap_contains_ignore_ascii(bytes, "ghostty") || cap_contains_ignore_ascii(bytes, "kitty") || cap_contains_ignore_ascii(bytes, "wezterm") || cap_contains_ignore_ascii(bytes, "alacritty") || cap_name_is_foot(value) || cap_contains_ignore_ascii(bytes, "iterm") || cap_contains_ignore_ascii(bytes, "xterm.js") || cap_contains_ignore_ascii(bytes, "terminology") || value.eq_ignore_ascii_case("rex") || value.eq_ignore_ascii_case("xterm-rex") || cap_is_extra_osc_host(value)
}

/// Whether terminal name `value` is known to support OSC 52 clipboard.
pub(crate) fn term_name_is_osc52(value: &str) -> bool {
let bytes = value.as_bytes();
cap_contains_ignore_ascii(bytes, "iterm") || cap_contains_ignore_ascii(bytes, "kitty") || cap_contains_ignore_ascii(bytes, "alacritty") || cap_contains_ignore_ascii(bytes, "wezterm") || cap_contains_ignore_ascii(bytes, "contour") || cap_name_is_foot(value) || cap_name_is_rio(value) || cap_contains_ignore_ascii(bytes, "ghostty") || cap_contains_ignore_ascii(bytes, "tmux") || cap_name_is_screen(value) || cap_is_extra_osc_host(value)
}

/// Whether XTVERSION terminal name `value` draws 24-bit colour.
pub(crate) fn term_name_is_truecolor(value: &str) -> bool {
value.eq_ignore_ascii_case("kitty") || value.eq_ignore_ascii_case("ghostty") || value.eq_ignore_ascii_case("WezTerm") || value.eq_ignore_ascii_case("foot") || value.eq_ignore_ascii_case("XTerm") || value.eq_ignore_ascii_case("iTerm2") || value.eq_ignore_ascii_case("iTerm.app") || value.eq_ignore_ascii_case("tmux")
}

pub(crate) fn cap_features_has_code_bytes(fb: &[u8], cb: &[u8]) -> bool {
let mut i: u64 = 0;
while i < fb.len() as u64 {
let c = fb[i as usize];
if !rt::text::is_ascii_alnum(c) {
break;
}
if !rt::text::is_ascii_upper(c) {
i += 1;
continue;
}
let start = i;
i += 1;
while i < fb.len() as u64 && rt::text::is_ascii_lower(fb[i as usize]) {
i += 1;
}
if rt::bytes::eq(&fb[start as usize..i as usize], cb) {
return true;
}
while i < fb.len() as u64 && fb[i as usize].is_ascii_digit() {
i += 1;
}
}
false
}

/// Whether `TERM_FEATURES`-style `features` contains the feature code `code`.
pub(crate) fn term_features_has_code(features: &str, code: &str) -> bool {
let fb = features.as_bytes();
let cb = code.as_bytes();
cap_features_has_code_bytes(fb, cb)
}

/// Notification protocol detected heuristically from terminal name `value`.
/// Delegates known `Kind` spellings directly to `term_kind_notify` and handles `TERM`/alias names.
pub(crate) fn term_name_notify_protocol(value: &str) -> NotifyProto {
let kind = term_kind_from_name(value);
if !matches!(kind, Kind::Unknown) {
return term_kind_notify(kind);
}
let bytes = value.as_bytes();
if cap_contains_ignore_ascii(bytes, "kitty") || cap_name_is_foot(value) {
return NotifyProto::Osc99;
}
if cap_contains_ignore_ascii(bytes, "ghostty") || cap_contains_ignore_ascii(bytes, "wezterm") || cap_contains_ignore_ascii(bytes, "warp") || cap_contains_ignore_ascii(bytes, "hterm") || value.eq_ignore_ascii_case("blink") || cap_contains_ignore_ascii(bytes, "contour") || cap_contains_ignore_ascii(bytes, "vte") || cap_contains_ignore_ascii(bytes, "gnome") || cap_contains_ignore_ascii(bytes, "tilix") || cap_contains_ignore_ascii(bytes, "terminator") || cap_contains_ignore_ascii(bytes, "xfce") || cap_contains_ignore_ascii(bytes, "rxvt") || cap_contains_ignore_ascii(bytes, "windows terminal") || cap_contains_ignore_ascii(bytes, "windows_terminal") || cap_contains_ignore_ascii(bytes, "terminology") {
return NotifyProto::Osc777;
}
if cap_contains_ignore_ascii(bytes, "iterm") || cap_contains_ignore_ascii(bytes, "apple_terminal") || cap_contains_ignore_ascii(bytes, "terminal.app") {
return NotifyProto::Osc9;
}
NotifyProto::None
}

pub(crate) fn cap_explicit_width_at(name: &str, maj: u16, min: u16) -> bool {
if name.eq_ignore_ascii_case("kitty") || name.eq_ignore_ascii_case("xterm-kitty") {
return maj > 0 || (maj == 0 && min >= 40);
}
if cap_name_is_foot(name) {
return maj > 1 || (maj == 1 && min >= 21);
}
false
}

pub(crate) fn cap_scaled_text_at(name: &str, maj: u16, min: u16) -> bool {
let kitty = name.eq_ignore_ascii_case("kitty") || name.eq_ignore_ascii_case("xterm-kitty");
kitty && (maj > 0 || (maj == 0 && min >= 40))
}

/// Whether terminal `name` version `version` supports OSC 66 explicit width.
pub(crate) fn term_explicit_width_supported(name: &str, version: &str) -> bool {
let (maj, min, _pat) = parse_version_triple(version);
cap_explicit_width_at(name, maj, min)
}

/// Whether terminal `name` version `version` supports OSC 66 scaled text (`s=2`).
pub(crate) fn term_scaled_text_supported(name: &str, version: &str) -> bool {
let (maj, min, _pat) = parse_version_triple(version);
cap_scaled_text_at(name, maj, min)
}

/// Reconciles `c.explicit_width` and `c.scaled_text` from `(base_ew, base_sc)` against
/// `c.force_explicit_width`, returning whether either flag changed.
pub(crate) fn cap_apply_explicit_width(c: &mut Caps, base_ew: bool, base_sc: bool) -> bool {
let (want_ew, want_sc) = match c.force_explicit_width {
Some(false) => (false, false),
Some(true) => (true, base_sc),
None => (base_ew, base_sc),
};
let mut changed = false;
if c.explicit_width != want_ew {
c.explicit_width = want_ew;
changed = true;
}
if c.scaled_text != want_sc {
c.scaled_text = want_sc;
changed = true;
}
changed
}

impl Caps {
/// Records the result of the two-probe OSC 66 CPR pair; returns true when either flag changed.
/// Positive `(2, 2|3)` enables explicit width (and scaled text at `3`); conclusive negative
/// `(1, 1)` clears inferred support. Reconciles both flags against `force_explicit_width`
/// (`.Some(false)` clears both; `.Some(true)` forces `explicit_width = true`).
pub fn apply_explicit_width_cpr(&mut self, first_col: u16, second_col: u16) -> bool {
if first_col == 2 && (second_col == 2 || second_col == 3) {
let scaled = second_col == 3;
self.explicit_width_probed = true;
self.probed_explicit_width = true;
self.probed_scaled_text = scaled;
return cap_apply_explicit_width(self, true, scaled);
}
if first_col == 1 && second_col == 1 {
self.explicit_width_probed = true;
self.probed_explicit_width = false;
self.probed_scaled_text = false;
return cap_apply_explicit_width(self, false, false);
}
false
}
}

impl Caps {
/// Applies version-based explicit-width inference for `name` / `version`.
/// Requires `mux is .None && !in_screen` and respects `force_explicit_width == .Some(false)`
/// as well as sent or completed CPR probes (`explicit_width_probed`).
pub fn apply_term_width(&mut self, name: &str, version: &str) -> bool {
if !matches!(self.mux, Mux::None) || self.in_screen || matches!(self.force_explicit_width, Some(false)) || self.explicit_width_probed {
return false;
}
let mut changed = false;
if term_explicit_width_supported(name, version) && !self.explicit_width {
self.explicit_width = true;
changed = true;
}
if term_scaled_text_supported(name, version) && !self.scaled_text {
self.scaled_text = true;
changed = true;
}
changed
}
}

impl Caps {
/// Applies version-based explicit-width inference from `term_name` / `term_version`.
pub fn infer_explicit_width(&mut self) -> bool {
let (name, version) = (self.term_name.clone(), self.term_version.clone());
self.apply_term_width(&name, &version)
}
}

impl Caps {
/// Whether desktop notifications are enabled (`notify` is not `.None`).
pub fn has_notifications(&self) -> bool {
!matches!(self.notify, NotifyProto::None)
}
}

pub(crate) fn cap_vte_triple_is_hyperlink(major: u16, minor: u16, patch: u16) -> bool {
if major >= 100 {
major >= 5202
} else {
major >= 1 || (major == 0 && (minor > 52 || (minor == 52 && patch >= 2)))
}
}

pub(crate) fn cap_identity_is_hyperlink(name: &str, kind: Kind) -> bool {
term_name_is_hyperlink(name) || matches!(kind, Kind::WindowsTerminal | Kind::VSCode)
}

pub(crate) fn cap_identity_is_osc52(name: &str, kind: Kind) -> bool {
term_name_is_osc52(name) || matches!(kind, Kind::WindowsTerminal | Kind::VSCode)
}

pub(crate) fn cap_kind_canonical_name(kind: Kind) -> Str {
match kind {
Kind::Ghostty => Str::lit("ghostty"),
Kind::Libghostty => Str::lit("libghostty"),
Kind::Kitty => Str::lit("kitty"),
Kind::WezTerm => Str::lit("WezTerm"),
Kind::Foot => Str::lit("foot"),
Kind::ITerm2 => Str::lit("iTerm2"),
Kind::Tmux => Str::lit("tmux"),
Kind::Screen => Str::lit("screen"),
Kind::Zellij => Str::lit("Zellij"),
Kind::Alacritty => Str::lit("alacritty"),
Kind::Vte => Str::lit("VTE"),
Kind::XTerm => Str::lit("XTerm"),
Kind::XTermJs => Str::lit("xterm.js"),
Kind::VSCode => Str::lit("vscode"),
Kind::WindowsTerminal => Str::lit("Windows Terminal"),
Kind::AppleTerminal => Str::lit("Apple_Terminal"),
Kind::Konsole => Str::lit("konsole"),
Kind::Rxvt => Str::lit("rxvt"),
Kind::Unknown => Str::new(),
}
}

impl Caps {
/// Computes the active `WidthMethod` from overrides, multiplexer, DECRPM 2027, and terminal identity.
pub fn select_width_method(&self) -> heme_ui_tokens::WidthMethod {
if let Some(value) = self.force_width {
return value;
}
match self.mux {
Mux::None => {},
Mux::Tmux => {
if self.from_xtversion || self.mode_2027 == MODE_2027_UNKNOWN {
let ok: bool = matches!(self.kind, Kind::Tmux) && tmux_supports_graphemes(self.ver_major, self.ver_minor);
return if ok && (self.from_xtversion || !self.env_tmux_inner) {
heme_ui_tokens::WidthMethod::Unicode
} else {
heme_ui_tokens::WidthMethod::Wcwidth
};
}
},
Mux::Screen => return heme_ui_tokens::WidthMethod::Wcwidth,
Mux::Zellij => return heme_ui_tokens::WidthMethod::Wcwidth,
}
let cls: u8 = cap_kind_width_class(self);
if self.mode_2027 == MODE_2027_UNKNOWN {
if cls == 1 {
return heme_ui_tokens::WidthMethod::Wcwidth;
}
if cls == 3 {
return heme_ui_tokens::WidthMethod::UnicodeWide;
}
return heme_ui_tokens::WidthMethod::Unicode;
}
if (self.mode_2027 == 0 || self.mode_2027 == 4) && cls != 2 {
return heme_ui_tokens::WidthMethod::Wcwidth;
}
if cls == 3 {
heme_ui_tokens::WidthMethod::UnicodeWide
} else {
heme_ui_tokens::WidthMethod::Unicode
}
}
}

impl Caps {
/// Whether a frame should be bracketed in DEC mode 2026 according to the synchronized-output policy.
/// In `.Auto` mode, local sessions stay optimistic (returning `true` even when `reply_settled && !sync`,
/// except tmux + `.Sixel`), while settled remote sessions require `!in_screen`, `mux is .None`, and `sync`.
pub fn should_sync_output(&self, frame: SyncFrame) -> bool {
match self.sync_mode {
SyncOutputMode::Always => true,
SyncOutputMode::Never => false,
SyncOutputMode::Auto => {
if matches!(self.mux, Mux::Tmux) && matches!(frame, SyncFrame::Sixel) {
return false;
}
if self.remote && self.reply_settled {
if !matches!(self.mux, Mux::None) || self.in_screen {
return false;
}
if !self.sync {
return false;
}
}
true
},
}
}
}

impl Caps {
/// Resolves `image_protocol` against terminal capabilities, overrides, and multiplexer policy.
/// GNU Screen and Zellij block both Kitty and Sixel graphics; tmux blocks Kitty and Auto while
/// permitting an explicit `.Sixel` override (which uses tmux DCS passthrough).
pub fn resolve_image_protocol(&self) -> ImageProtocol {
if self.graphics_disabled || self.in_screen || matches!(self.mux, Mux::Screen | Mux::Zellij) {
return ImageProtocol::Blocks;
}
match self.image_protocol {
ImageProtocol::Kitty => if matches!(self.mux, Mux::Tmux) {
ImageProtocol::Blocks
} else {
ImageProtocol::Kitty
},
ImageProtocol::Sixel => {
let refuse = !matches!(self.mux, Mux::Tmux) && !self.sixel && ((self.from_xtversion && matches!(self.kind, Kind::Kitty)) || (!self.from_xtversion && matches!(self.kind, Kind::AppleTerminal)));
if refuse {
ImageProtocol::Blocks
} else {
ImageProtocol::Sixel
}
},
ImageProtocol::Blocks => ImageProtocol::Blocks,
ImageProtocol::Auto => {
if matches!(self.mux, Mux::Tmux) {
return ImageProtocol::Blocks;
}
if self.kitty_graphics && !(self.from_xtversion && matches!(self.kind, Kind::XTermJs)) {
return ImageProtocol::Kitty;
}
if self.sixel {
return ImageProtocol::Sixel;
}
ImageProtocol::Blocks
},
}
}
}

impl Caps {
/// Missing or inconclusive clipboard replies stay optimistic; only Unsupported blocks OSC 52 writes.
pub fn can_write_clipboard(&self) -> bool {
!matches!(self.osc52_support, Support::Unsupported)
}
}

/// Terminal capabilities resolved from an explicit `Env` snapshot, applying terminal- and
/// multiplexer-specific quirks (GNU screen 256-color cap, SSH/mosh identity isolation, tmux/Zellij
/// precedence, VS Code Kitty disable, and initial `WidthMethod`).
pub fn caps_from_term_env(env: &Env) -> Caps {
let prog_clean = match &env.program {
Some(value) => !value.is_empty() && !has_term_hazard(value),
None => false,
};
let prog: Option<Str> = if env.remote || !prog_clean {
None
} else {
env.program.clone()
};
let prog_ver: &str = if env.remote {
""
} else {
let raw_v = env.program_version.as_deref().unwrap_or("");
&(if !has_term_hazard(raw_v) {
raw_v
} else {
""
})
};
let mut kind: Kind = match &prog {
Some(value) => term_kind_from_name(value),
None => Kind::Unknown,
};
let in_screen: bool = env.has_sty || (!env.has_tmux && !env.has_zellij && !env.term_name.starts_with("tmux") && (env.term_name.starts_with("screen") || (!env.remote && matches!(kind, Kind::Screen))));
let depth: ColorDepth = if env.no_color || env.term_name == "dumb" {
ColorDepth::Mono
} else if env.force_truecolor {
ColorDepth::Truecolor
} else if in_screen {
ColorDepth::C256
} else if env.colorterm.eq_ignore_ascii_case("truecolor") || env.colorterm.eq_ignore_ascii_case("24bit") || env.term_name.ends_with("-direct") || (!env.remote && env.has_wt_session) {
ColorDepth::Truecolor
} else if env.term_name.ends_with("-256color") || env.term_name.contains("256color") {
ColorDepth::C256
} else {
ColorDepth::C16
};
let specified: bool = matches!(&env.glyph, Some(value) if matches!(glyphs_named(value), Some(_)));
let (mut vmaj, mut vmin, mut vpat): (u16, u16, u16) = if matches!(kind, Kind::Unknown) {
(0, 0, 0)
} else {
parse_version_triple(prog_ver)
};
let mut mux: Mux = Mux::None;
let mut explicit_pos: bool = false;
let mut cleared_prog = false;
if !env.remote && env.has_tmux {
mux = Mux::Tmux;
explicit_pos = true;
if matches!(kind, Kind::Unknown) {
kind = Kind::Tmux;
vmaj = 0;
vmin = 0;
vpat = 0;
}
} else if !env.remote && env.has_zellij {
mux = Mux::Zellij;
if !matches!(kind, Kind::Zellij) {
vmaj = 0;
vmin = 0;
vpat = 0;
cleared_prog = matches!(prog, Some(_));
}
kind = Kind::Zellij;
} else if in_screen {
mux = Mux::Screen;
explicit_pos = true;
if matches!(kind, Kind::Unknown) {
kind = Kind::Screen;
vmaj = 0;
vmin = 0;
vpat = 0;
}
} else if !env.remote && (env.term_name.starts_with("tmux") || matches!(kind, Kind::Tmux)) {
mux = Mux::Tmux;
explicit_pos = true;
} else if !env.remote && matches!(kind, Kind::Zellij) {
mux = Mux::Zellij;
}
let is_kitty_term: bool = env.term_name.starts_with("xterm-kitty") || env.term_name.starts_with("kitty");
let is_ghostty_term: bool = env.term_name.starts_with("xterm-ghostty") || env.term_name.starts_with("ghostty");
let xterm_or_empty: bool = env.term_name.is_empty() || (env.term_name.starts_with("xterm") && !is_kitty_term && !is_ghostty_term);
let term_matches_kind: bool = match kind {
Kind::Ghostty | Kind::Libghostty => is_ghostty_term,
Kind::Kitty => is_kitty_term,
Kind::WezTerm => env.term_name.starts_with("wezterm"),
Kind::Foot => cap_name_is_foot(&env.term_name),
Kind::ITerm2 => env.term_name.starts_with("iterm"),
Kind::Alacritty => env.term_name.starts_with("alacritty"),
Kind::Vte => env.term_name.starts_with("vte") || env.term_name.starts_with("gnome"),
Kind::Konsole => env.term_name.starts_with("konsole"),
Kind::Rxvt => env.term_name.starts_with("rxvt") || env.term_name.starts_with("urxvt"),
Kind::Unknown | Kind::Tmux | Kind::Screen | Kind::Zellij | Kind::XTerm | Kind::XTermJs | Kind::VSCode | Kind::WindowsTerminal | Kind::AppleTerminal => false,
};
let mut identity_mismatch = false;
if !xterm_or_empty && !term_matches_kind && !matches!(kind, Kind::Unknown | Kind::Tmux | Kind::Zellij | Kind::Screen) {
// TERM identifies the innermost terminal; ignore an inherited TERM_PROGRAM from an outer terminal.
kind = Kind::Unknown;
vmaj = 0;
vmin = 0;
vpat = 0;
identity_mismatch = true;
}
let has_prog: bool = matches!(prog, Some(_));
let inherited_xterm_env = xterm_or_empty && !has_prog && !env.has_konsole;
let alacritty_env = env.has_alacritty && inherited_xterm_env && matches!(kind, Kind::Unknown);
if !env.remote && (env.term_name.contains("alacritty") || alacritty_env || matches!(kind, Kind::Alacritty)) {
explicit_pos = true;
}
let env_wcwidth: bool = !env.remote && (env.has_termux || env.has_vhs || env.term_name.starts_with("alacritty") || env.term_name.starts_with("rxvt") || (xterm_or_empty && matches!(kind, Kind::VSCode | Kind::AppleTerminal)) || (inherited_xterm_env && (env.has_vte || env.has_xterm || env.has_alacritty)));
let env_grapheme: bool = !env.remote && (is_kitty_term || matches!(kind, Kind::Kitty | Kind::ITerm2));
let known_osc: bool = env.term_name != "dumb" && !env.remote && term_kind_supports_octants(kind);
let prog_str = prog.as_deref().unwrap_or("");
let clean_identity = !identity_mismatch && !cleared_prog;
let prog_b = prog_str.as_bytes();
let ver_b = prog_ver.as_bytes();
let term_field_name: Str = if env.remote || !clean_identity {
Str::new()
} else {
let limit = rt::bytes::utf8_safe_prefix_len(prog_b, CAP_MAX_TERM_NAME);
bytes_to_str(&prog_b[..limit as usize]).unwrap_or_default()
};
let term_field_version: Str = if env.remote || !clean_identity || !has_prog {
Str::new()
} else {
let limit = rt::bytes::utf8_safe_prefix_len(ver_b, CAP_MAX_TERM_VERSION);
bytes_to_str(&ver_b[..limit as usize]).unwrap_or_default()
};
let vte_hyperlink = match &env.vte_version {
Some(value) => {
let vb = value.as_bytes();
match cap_parse_dec_u32_sat(vb) {
Some(num) => num >= 5202,
None => false,
}
},
None => false,
};
let wt_hyperlink = env.has_wt_session && xterm_or_empty;
let expanded_hyper = env.term_name != "dumb" && !env.remote && matches!(mux, Mux::None) && (term_name_is_hyperlink(&env.term_name) || (clean_identity && (term_name_is_hyperlink(prog_str) || vte_hyperlink || wt_hyperlink)));
let osc8: bool = match env.force_hyperlink {
Some(value) => value,
None => known_osc || expanded_hyper,
};
// Gate OSC 52 off under Zellij (matching XTVERSION) and retain broad 256color/xterm terms for OpenTUI parity.
let expanded_osc52 = env.term_name != "dumb" && !env.remote && !matches!(mux, Mux::Zellij) && (term_name_is_osc52(&env.term_name) || env.term_name.contains("256color") || env.term_name.contains("xterm") || (clean_identity && (env.has_wt_session || vte_hyperlink || term_name_is_osc52(prog_str))));
let mut notify: NotifyProto = if env.remote {
NotifyProto::None
} else if env.has_wt_session {
NotifyProto::Osc777
} else {
term_kind_notify(kind)
};
if !env.remote && matches!(mux, Mux::None) {
let detected = if has_prog && clean_identity {
term_name_notify_protocol(prog_str)
} else {
term_name_notify_protocol(&env.term_name)
};
if matches!(detected, NotifyProto::Osc99) && matches!(notify, NotifyProto::Osc777) {
notify = NotifyProto::Osc99;
} else if matches!(notify, NotifyProto::None) {
notify = detected;
}
if let Some(features) = &env.term_features && term_features_has_code(features, "No") && matches!(notify, NotifyProto::None) {
notify = NotifyProto::Osc9;
}
}
let mut notify_override: Option<NotifyProto> = None;
if let Some(value) = &env.notification_protocol {
if is_override_disabled(value) {
notify = NotifyProto::None;
notify_override = Some(NotifyProto::None);
} else if value.eq_ignore_ascii_case("osc99") {
notify = NotifyProto::Osc99;
notify_override = Some(NotifyProto::Osc99);
} else if value.eq_ignore_ascii_case("osc777") {
notify = NotifyProto::Osc777;
notify_override = Some(NotifyProto::Osc777);
} else if value.eq_ignore_ascii_case("osc9") {
notify = NotifyProto::Osc9;
notify_override = Some(NotifyProto::Osc9);
}
}
if let Some(value) = &env.notifications && is_override_disabled(value) {
notify = NotifyProto::None;
notify_override = Some(NotifyProto::None);
}
if matches!(mux, Mux::Zellij) && matches!(notify_override, None) {
notify = NotifyProto::None;
}
let graphics_disabled = matches!(&env.graphics, Some(value) if is_override_disabled(value));
let mut image_protocol: ImageProtocol = ImageProtocol::Auto;
if let Some(value) = &env.image_protocol {
if value.eq_ignore_ascii_case("auto") {
image_protocol = ImageProtocol::Auto;
} else if value.eq_ignore_ascii_case("kitty") {
image_protocol = ImageProtocol::Kitty;
} else if value.eq_ignore_ascii_case("sixel") {
image_protocol = ImageProtocol::Sixel;
} else if value.eq_ignore_ascii_case("blocks") {
image_protocol = ImageProtocol::Blocks;
}
}
// Neither kitty nor foot sets TERM_PROGRAM; leave OSC 66 to XTVERSION, CPR, or explicit override.
let explicit_width = matches!(env.force_explicit_width, Some(true));
let scaled_text = false;
let mut c: Caps = Caps { color: depth, glyphs: match &env.glyph {
Some(value) => match glyphs_named(value) {
Some(named) => named,
None => if env.term_name == "dumb" {
Glyphs::Ascii
} else if known_osc {
Glyphs::Octant
} else {
Glyphs::Block
},
},
None => if env.term_name == "dumb" {
Glyphs::Ascii
} else if known_osc {
Glyphs::Octant
} else {
Glyphs::Block
},
}, glyph_override: specified || env.term_name == "dumb", osc8, osc52: in_screen || expanded_osc52, rep: known_osc, bce: !in_screen, mux, kind, ver_major: vmaj, ver_minor: vmin, ver_patch: vpat, remote: env.remote, in_screen, env_tmux_inner: env.has_sty || env.has_zellij, env_wcwidth_hint: env_wcwidth, env_grapheme_hint: env_grapheme, kitty_keyboard: !matches!(kind, Kind::VSCode), explicit_cursor_pos: explicit_pos, force_width: env.force_width, notify, force_truecolor: env.force_truecolor, force_hyperlink: env.force_hyperlink, explicit_width, scaled_text, bracketed_paste: true, focus_tracking: true, image_protocol, graphics_disabled, term_name: term_field_name, term_version: term_field_version, notify_override, force_explicit_width: env.force_explicit_width, grapheme_clusters: false, from_xtversion: false, mode_2027: MODE_2027_UNKNOWN, width_method: heme_ui_tokens::WidthMethod::Unicode, sgr_pixels: false, kitty_graphics: false, sixel: false, sync: false, color_scheme_updates: false, program_status: false, osc52_support: Support::Unknown, kitty_graphics_queried: false, sixel_queried: false, reply_settled: false, sync_mode: SyncOutputMode::Auto, explicit_width_probed: false, bracketed_paste_queried: false, notify_queried: false, kitty_keyboard_queried: false, cpr_startup_seen: false, explicit_width_probe_first_col: 0, xt_hyperlink: false, xt_sixel: false, probed_explicit_width: false, probed_scaled_text: false, probed_notify: NotifyProto::None };
c.width_method = c.select_width_method();
c
}

pub fn caps_for(term_name: &str, colorterm: &str, glyph: &Option<Str>, program: &Option<Str>) -> Caps {
caps_for_env(term_name, colorterm, glyph, program, false)
}

/// Terminal capabilities from environment values plus whether `NO_COLOR` disables colour.
pub fn caps_for_env(term_name: &str, colorterm: &str, glyph: &Option<Str>, program: &Option<Str>, no_color: bool) -> Caps {
caps_from_term_env(&Env { term_name: rt::owned(&term_name), colorterm: rt::owned(&colorterm), glyph: glyph.clone(), program: program.clone(), no_color, program_version: None, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None, force_explicit_width: None, graphics: None, image_protocol: None, notification_protocol: None, notifications: None, term_features: None, vte_version: None })
}

pub(crate) fn cap_env_present(name: &str) -> bool {
matches!(rt::sys::env::var(name), Some(_))
}

pub(crate) fn cap_env_nonempty(name: &str) -> bool {
match rt::sys::env::var(name) {
Some(value) => !value.is_empty(),
None => false,
}
}

pub(crate) fn cap_env_force_width() -> Option<heme_ui_tokens::WidthMethod> {
if cap_env_present("BLOOD_TERM_NOZWJ") || cap_env_present("OPENTUI_FORCE_NOZWJ") {
Some(heme_ui_tokens::WidthMethod::NoZwj)
} else if cap_env_present("BLOOD_TERM_UNICODE") || cap_env_present("OPENTUI_FORCE_UNICODE") {
Some(heme_ui_tokens::WidthMethod::Unicode)
} else if cap_env_present("BLOOD_TERM_WCWIDTH") || cap_env_present("OPENTUI_FORCE_WCWIDTH") {
Some(heme_ui_tokens::WidthMethod::Wcwidth)
} else {
None
}
}

pub(crate) fn cap_env_force_truecolor() -> bool {
cap_is_true_flag(&rt::sys::env::var("OPENTUI_FORCE_TRUECOLOR")) || cap_is_true_flag(&rt::sys::env::var("BLOOD_TERM_TRUECOLOR"))
}

/// Terminal capabilities read from the shell environment (`NO_COLOR` non-empty selects
/// `std.sys.ColorDepth.Mono`). Under SSH/mosh (`remote = true`), inherited local terminal identity is
/// isolated while preserving explicit Blood user overrides (`BLOOD_TERM_GLYPHS`, `BLOOD_TERM_*`,
/// `OPENTUI_FORCE_*`, `FORCE_HYPERLINK`). Use `caps_from_remote_env()` for strict OpenTUI
/// `forwardEnvKeys` isolation (which also drops `BLOOD_TERM_GLYPHS` and `ZELLIJ*`).
pub fn caps_from_env() -> Caps {
let remote = cap_env_present("SSH_CONNECTION") || cap_env_present("SSH_CLIENT") || cap_env_present("SSH_TTY") || cap_env_present("MOSH_CONNECTION");
let mut env = cap_read_forwardable_env(remote);
env.glyph = rt::sys::env::var("BLOOD_TERM_GLYPHS");
env.program = rt::sys::env::var("TERM_PROGRAM");
env.program_version = rt::sys::env::var("TERM_PROGRAM_VERSION");
env.has_zellij = cap_env_present("ZELLIJ") || cap_env_present("ZELLIJ_SESSION_NAME") || cap_env_present("ZELLIJ_PANE_ID");
env.has_wt_session = cap_env_present("WT_SESSION");
env.has_vhs = cap_env_present("VHS_RECORD");
env.has_vte = cap_env_present("VTE_VERSION");
env.has_xterm = cap_env_present("XTERM_VERSION");
env.has_konsole = cap_env_present("KONSOLE_VERSION");
env.has_termux = cap_env_present("TERMUX_VERSION");
env.has_alacritty = cap_env_present("ALACRITTY_SOCKET") || cap_env_present("ALACRITTY_LOG");
env.term_features = rt::sys::env::var("TERM_FEATURES");
env.vte_version = rt::sys::env::var("VTE_VERSION");
caps_from_term_env(&env)
}

/// Reads the remote-forwardable subset of environment keys shared by `caps_from_env` and
/// `caps_from_remote_env` without reading dropped local-only identity keys.
pub(crate) fn cap_read_forwardable_env(remote: bool) -> Env {
Env { term_name: rt::sys::env::var("TERM").unwrap_or_default(), colorterm: rt::sys::env::var("COLORTERM").unwrap_or_default(), no_color: cap_env_nonempty("NO_COLOR"), has_tmux: cap_env_nonempty("TMUX"), has_sty: cap_env_present("STY"), remote, force_hyperlink: cap_parse_override(&rt::sys::env::var("FORCE_HYPERLINK"), CapOverrideMode::Lenient), force_truecolor: cap_env_force_truecolor(), force_width: cap_env_force_width(), force_explicit_width: cap_parse_override(&rt::sys::env::var("OPENTUI_FORCE_EXPLICIT_WIDTH"), CapOverrideMode::Strict), graphics: rt::sys::env::var("OPENTUI_GRAPHICS"), image_protocol: rt::sys::env::var("OPENTUI_IMAGE_PROTOCOL"), notification_protocol: rt::sys::env::var("OPENTUI_NOTIFICATION_PROTOCOL"), notifications: rt::sys::env::var("OPENTUI_NOTIFICATIONS"), glyph: None, program: None, program_version: None, has_zellij: false, has_wt_session: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, term_features: None, vte_version: None }
}

/// Terminal capabilities for an isolated remote session resolved from an explicit `Env` snapshot.
/// Keeps only the remote-forwardable keys (colour depth, GNU Screen detection, `has_tmux` so
/// `TERM=screen*` inside remote tmux is not misclassified as GNU Screen while awaiting XTVERSION,
/// and application overrides) and drops local terminal identity (`BLOOD_TERM_GLYPHS`, `ZELLIJ*`,
/// `TERM_PROGRAM`, `TERM_FEATURES`, `VTE_VERSION`, `WT_SESSION`, and emulator markers).
pub fn caps_from_remote_env_snapshot(env: &Env) -> Caps {
caps_from_term_env(&Env { term_name: env.term_name.clone(), colorterm: env.colorterm.clone(), no_color: env.no_color, has_tmux: env.has_tmux, has_sty: env.has_sty, remote: true, force_hyperlink: env.force_hyperlink, force_truecolor: env.force_truecolor, force_width: env.force_width, force_explicit_width: env.force_explicit_width, graphics: env.graphics.clone(), image_protocol: env.image_protocol.clone(), notification_protocol: env.notification_protocol.clone(), notifications: env.notifications.clone(), glyph: None, program: None, program_version: None, has_zellij: false, has_wt_session: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, term_features: None, vte_version: None })
}

/// Terminal capabilities for an isolated remote session read from the process environment,
/// applying the same remote-forwardable subset as `caps_from_remote_env_snapshot`.
pub fn caps_from_remote_env() -> Caps {
caps_from_remote_env_snapshot(&cap_read_forwardable_env(true))
}

/// The look `caps` describes on `theme`: its colour depth, OSC 8 links, background-erase support,
/// explicit-cursor-position preference, and active grapheme width method.
pub fn look_from_caps(c: &Caps, theme: heme_ui_tokens::Theme) -> Look {
Look { theme, depth: c.color, links: c.osc8, bce: c.bce, glyphs: c.glyphs, glyph_override: c.glyph_override, explicit_cursor_pos: c.explicit_cursor_pos, width_method: c.width_method, block_truecolor: c.in_screen && !c.force_truecolor, force_truecolor: c.force_truecolor, force_hyperlink: c.force_hyperlink, undercurl: false, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }
}

/// No visible probe, every question on: today's behaviour.
pub fn write_caps_probe(out: &mut Bytes) {
write_caps_probe_options(out, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
}

/// Separate XTGETTCAP queries for `RGB` (`524742`) and `Tc` (`5463`). Kept as two DCS frames
/// because xterm stops scanning a combined list at the first unknown capability name.
pub(crate) const XTGETTCAP_TRUECOLOR_QUERY: &str = "\u{1b}P+q524742\u{1b}\\\u{1b}P+q5463\u{1b}\\";

/// Whether a startup probe batch includes the raw DCS `XTGETTCAP` truecolor queries.
#[derive(Clone, Copy, Debug)]
pub(crate) enum XtgettcapProbe {
Emit,
Skip,
}

/// No visible probe on terminals that handle DCS queries. The capability queries (XTGETTCAP RGB
/// and Tc, XTVERSION, OSC 11, and DECRQM, with pixel mouse only under `mouse`) under `probes`;
/// the guard's probe (sync under `probes`, Kitty keyboard flags under `kitty`, then DA1) last.
/// Pure: does not inspect `std.sys.Env` for GNU screen (`Host.open`, `Host.open_options`, and
/// `host_open_fds` skip `XTGETTCAP` when `caps_from_env().in_screen` is true).
pub fn write_caps_probe_options(out: &mut Bytes, opts: HostOptions) {
write_caps_probe_for(out, opts, XtgettcapProbe::Emit);
}

/// Shared writer for `write_caps_probe_options` and `host_ask`. GNU screen treats `ESC P ... ESC \`
/// as passthrough and prints `+q524742` and `+q5463` directly to the outer terminal, so callers
/// inside GNU screen pass `.Skip`.
pub(crate) fn write_caps_probe_for(out: &mut Bytes, options: HostOptions, xtgettcap: XtgettcapProbe) {
if options.probes {
if matches!(xtgettcap, XtgettcapProbe::Emit) {
rt::push_bytes(out, XTGETTCAP_TRUECOLOR_QUERY.as_bytes());
}
rt::push_bytes(out, "\u{1b}[>q\u{1b}]11;?\u{1b}\\".as_bytes());
rt::push_bytes(out, "\u{1b}[?2031$p\u{1b}[?2027$p".as_bytes());
if options.mouse {
rt::push_bytes(out, "\u{1b}[?1016$p".as_bytes());
}
}
write_probe_options(out, options);
}

/// Options for `write_caps_probe_extended`. `probes` gates every query group except `kitty` and
/// `da1`; `mouse` is gated under `decrqm` (`CSI ? 1016 $ p`), and `truecolor` is gated under
/// `xtgettcap` (`RGB` and `Tc`). Set `xtgettcap: false` when `Caps.in_screen` is true (from
/// `caps_from_env`, `caps_from_term_env`, or `Screen.from_caps`; `Screen.new` seeds
/// `caps.in_screen` from `Look.block_truecolor`, which `look_from_caps` clears when
/// `force_truecolor` is set) so GNU screen does not print raw DCS bodies as visible text. Callers
/// disabling `cursor_position` while keeping `explicit_width` enabled should set
/// `Caps.cpr_startup_seen = true` before feeding replies to `Caps.apply_reply_raw`. Callers
/// enabling `explicit_width` (with `probes: true`) should also set
/// `Caps.explicit_width_probed = true` before feeding replies so XTVERSION does not infer
/// OSC 66 support ahead of the CPR pair; once set, an unanswered or inconclusive probe remains
/// indistinguishable from `(1, 1)` and permanently suppresses version-based inference (DA1
/// settlement does not clear it).
#[derive(Clone, Copy, Debug)]
pub struct ExtendedProbeOptions {
pub probes: bool,
pub osc10: bool,
pub osc11: bool,
pub cursor_position: bool,
pub decrqm: bool,
pub mouse: bool,
pub xtgettcap: bool,
pub truecolor: bool,
pub xtversion: bool,
pub graphics: bool,
pub sixel: bool,
pub explicit_width: bool,
pub notifications: bool,
pub program_status: bool,
pub kitty: bool,
pub da1: bool,
}

/// Emits the full OpenTUI capability probe batch: theme colours, startup cursor report, DECRQM
/// modes, XTGETTCAP colour/clipboard, XTVERSION, Kitty keyboard and graphics, Sixel geometry,
/// OSC 66 width probes, notification/program-status queries, and the trailing DA1 sentinel.
/// Note: when `options.explicit_width` is true, the OSC 66 probe writes two spaces at row 2 col 1
/// between DECSC/DECRC (`ESC 7` / `ESC 8`), which restores cursor state (not overwritten cells)
/// and uses the terminal's saved-cursor slot (shared across screens on some multiplexers such as
/// tmux and GNU screen). Run on the alternate screen before first paint; set
/// `explicit_width: false` on primary-screen, inline, or live surfaces.
pub fn write_caps_probe_extended(out: &mut Bytes, options: ExtendedProbeOptions) {
if options.probes {
if options.osc10 {
rt::push_bytes(out, "\u{1b}]10;?\u{1b}\\".as_bytes());
}
if options.osc11 {
rt::push_bytes(out, "\u{1b}]11;?\u{1b}\\".as_bytes());
}
if options.cursor_position {
rt::push_bytes(out, "\u{1b}[6n".as_bytes());
}
if options.decrqm {
rt::push_bytes(out, "\u{1b}[?1004$p".as_bytes());
if options.mouse {
rt::push_bytes(out, "\u{1b}[?1016$p".as_bytes());
}
rt::push_bytes(out, "\u{1b}[?2004$p\u{1b}[?2026$p\u{1b}[?2027$p\u{1b}[?2031$p".as_bytes());
}
if options.xtgettcap {
if options.truecolor {
rt::push_bytes(out, XTGETTCAP_TRUECOLOR_QUERY.as_bytes());
}
rt::push_bytes(out, "\u{1b}P+q4d73\u{1b}\\".as_bytes());
}
if options.xtversion {
rt::push_bytes(out, "\u{1b}[>q".as_bytes());
}
if options.graphics {
rt::push_bytes(out, "\u{1b}_Gi=".as_bytes());
rt::bytes::bytes_::push_u64(out, KITTY_GRAPHICS_PROBE_ID as u64);
rt::push_bytes(out, ",s=1,v=1,a=q,t=d,f=24;AAAA\u{1b}\\".as_bytes());
}
if options.sixel {
rt::push_bytes(out, "\u{1b}[?2;1;0S".as_bytes());
}
if options.explicit_width {
rt::push_bytes(out, "\u{1b}7\u{1b}[2H\u{1b}]66;w=1; \u{1b}\\\u{1b}[6n".as_bytes());
rt::push_bytes(out, "\u{1b}[2H\u{1b}]66;s=2; \u{1b}\\\u{1b}[6n\u{1b}8".as_bytes());
}
if options.notifications {
rt::push_bytes(out, "\u{1b}]99;i=".as_bytes());
rt::push_bytes(out, CAP_NOTIFY_QUERY_ID.as_bytes());
rt::push_bytes(out, ":p=?;\u{1b}\\\u{1b}]1337;Capabilities\u{1b}\\".as_bytes());
}
if options.program_status {
rt::push_bytes(out, "\u{1b}]7501;?\u{1b}\\".as_bytes());
}
}
if options.kitty {
rt::push_bytes(out, "\u{1b}[?u".as_bytes());
}
if options.da1 {
rt::push_bytes(out, "\u{1b}[c".as_bytes());
}
}

// --- Palette and box fallback ---
// Palette and box fallback at the boundary between a painted grid and its wire encoding.
#[derive(Clone, Copy, Debug)]
pub struct CapLab {
pub l: f64,
pub a: f64,
pub b: f64,
}

#[derive(Clone, Debug)]
pub struct CapPalette {
pub entries: Vec<CapLab>,
}

/// Linear sRGB (the cubic approximation to the sRGB transfer curve).
pub(crate) fn cap_linear(byte: u32) -> f64 {
let x: f64 = byte as f64 / 255.0;
x * (x * (x * 0.305306011 + 0.682171111) + 0.012522878)
}

pub(crate) fn oklab_from_linear(r: f64, g: f64, b: f64) -> CapLab {
let l: f64 = rt::math::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
let m: f64 = rt::math::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
let s: f64 = rt::math::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
CapLab { l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s }
}

pub(crate) fn cap_lab(rgb: u32) -> CapLab {
oklab_from_linear(cap_linear((rgb >> 16) & 255), cap_linear((rgb >> 8) & 255), cap_linear(rgb & 255))
}

pub(crate) fn cap_cube(i: u32) -> u32 {
if i == 0 {
0
} else {
55 + 40 * i
}
}

pub(crate) fn cap_rgb(i: u32) -> u32 {
if i < 16 {
let ansi: [u32; 16] = [0, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080, 0x008080, 0xc0c0c0, 0x808080, 0xff0000, 0x00ff00, 0xffff00, 0x0000ff, 0xff00ff, 0x00ffff, 0xffffff];
ansi[i as u64 as usize]
} else if i < 232 {
let n: u32 = i - 16;
(cap_cube(n / 36) << 16) | (cap_cube(n / 6 % 6) << 8) | cap_cube(n % 6)
} else {
(8 + 10 * (i - 232)) * 0x010101
}
}

/// Build once, outside the frame loop.
pub(crate) fn cap_palette() -> CapPalette {
let mut entries: Vec<CapLab> = Vec::new();
for i in 0u64..256 {
entries.push(cap_lab(cap_rgb(i as u32)));
}
CapPalette { entries }
}

#[inline]
pub(crate) fn cap_dist2(a: CapLab, b: CapLab) -> f64 {
let dl: f64 = a.l - b.l;
let da: f64 = a.a - b.a;
let db: f64 = a.b - b.b;
dl * dl + da * da + db * db
}

pub(crate) fn cap_nearest(p: &CapPalette, target: CapLab, start: u64, end: u64) -> u8 {
let blen: u64 = p.entries.len() as u64;
if blen == 0 || start >= blen {
return 0;
}
let lim: u64 = end.min(blen);
if start >= lim {
return start as u8;
}
let es = &p.entries[..lim as usize];
{
let (mut i, mut best, mut cost): (u64, u64, f64) = (start, start, 10.0);
loop {
if i == lim {
break best as u8;
} else {
let d: f64 = cap_dist2(target, es[i as usize]);
if d < cost {
{
(i, best, cost) = (i + 1, i, d);
continue;
};
} else {
{
i = i + 1;
continue;
};
}
}
}
}
}

// --- Root ground colour (OSC 11) ---
// Whose colour the root surface is.
//
// A terminal shows its own background around the cell grid (the window's padding), and no
// colour an app paints meets it unless it is that colour. There are two answers:
// - Follow (`Look.ground.follow = true`). `Base` is the terminal's default
//   background, drawn as the default colour and never as a copy of it, so it meets the padding
//   on every terminal, keeps a translucent or picture background, and needs no answer from the
//   terminal. When the terminal says what that colour is (the reply to `OSC 11 ; ?`), the theme
//   is the dark or light one that suits it and every other surface is that colour moved by the
//   theme's own steps in OKLCH. Where the terminal never says, the other surfaces are the
//   theme's as designed, on a `Base` that still meets the padding.
// - Own (`Look.ground.follow = false`, the default). Every surface is painted with the theme's `Base`
//   colour. `OSC 111` is intentionally never emitted on teardown because in Ghostty an OSC 111
//   reset poisons subsequent OSC 11 background reporting on system theme switches. A terminal
//   that ignores OSC 11 shows the theme's `Base` inside its own padding, as an app that paints
//   its background always has.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
pub follow: bool,
/// The terminal's background, once it has said.
pub rgb: Option<u32>,
/// With `rgb`: each surface by its `ui.Tone.slot`, as sRGB bytes and as an xterm index.
pub tones: [u32; 5],
pub c256: [u8; 5],
}

pub(crate) fn gr_unit(x: f64) -> f64 {
if x < 0.0 {
0.0
} else if x > 1.0 {
1.0
} else {
x
}
}

/// The linear light of an sRGB byte, by the exact transfer curve: the cubic `cap_lab` uses is
/// two or three bytes out near black, where a dark ground's surfaces are.
pub(crate) fn gr_linear(byte: u32) -> f64 {
let c = byte as f64 / 255.0;
if c <= 0.04045 {
c / 12.92
} else {
let y = (c + 0.055) / 1.055;
let r = {
let (mut i, mut r): (u64, f64) = (0, 1.0);
loop {
if i == 24 {
break r;
} else {
{
(i, r) = (i + 1, (4.0 * r + y / (r * r * r * r)) / 5.0);
continue;
};
}
}
};
y * y * r * r
}
}

/// The sRGB byte of linear light `v`: `v` to the power 5/12 is the fifth power of its twelfth root.
pub(crate) fn gr_byte(v: f64) -> u32 {
let c = if v <= 0.0031308 {
12.92 * gr_unit(v)
} else {
let t = rt::math::cbrt(gr_unit(v)).sqrt().sqrt();
1.055 * t * t * t * t * t - 0.055
};
(gr_unit(c) * 255.0 + 0.5) as u32
}

pub(crate) fn gr_lab(rgb: u32) -> CapLab {
oklab_from_linear(gr_linear((rgb >> 16) & 255), gr_linear((rgb >> 8) & 255), gr_linear(rgb & 255))
}

pub(crate) fn gr_rgb(c: CapLab) -> u32 {
let l1 = c.l + 0.3963377774 * c.a + 0.2158037573 * c.b;
let m1 = c.l - 0.1055613458 * c.a - 0.0638541728 * c.b;
let s1 = c.l - 0.0894841775 * c.a - 1.2914855480 * c.b;
let l = l1 * l1 * l1;
let m = m1 * m1 * m1;
let s = s1 * s1 * s1;
let r = gr_byte(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s);
let g = gr_byte(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s);
let b = gr_byte(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s);
(r << 16) | (g << 8) | b
}

/// `rgb` moved as far as the theme moves from `Base` to `t`: the same step in lightness and in
/// chroma, at `rgb`'s own hue, or the theme's when `rgb` is a grey.
pub(crate) fn ground_step(rgb: u32, th: heme_ui_tokens::Theme, t: heme_ui_tokens::Tone) -> u32 {
let base = th.tone(heme_ui_tokens::Tone::Base);
let row = th.tone(t);
let from = gr_lab(rgb);
let c0 = (from.a * from.a + from.b * from.b).sqrt();
let hue = if c0 > 0.0005 {
from
} else {
gr_lab(base.rgb)
};
let hc = (hue.a * hue.a + hue.b * hue.b).sqrt();
let l = gr_unit(from.l + row.l as f64 - base.l as f64);
let c = c0 + row.c as f64 - base.c as f64;
let k = if hc > 0.0 && c > 0.0 {
c / hc
} else {
0.0
};
gr_rgb(CapLab { l, a: hue.a * k, b: hue.b * k })
}

impl Ground {
/// `g` once the terminal has said its background is `rgb`, with the surfaces of theme `th`.
pub fn heard(self, rgb: u32, th: heme_ui_tokens::Theme, p: &CapPalette) -> Ground {
let mut out = Ground { follow: self.follow, rgb: Some(rgb), tones: [0u32; 5], c256: [0u8; 5] };
for &t in heme_ui_tokens::TONE_SLOTS.iter() {
let i = t.slot();
let c = if matches!(t, heme_ui_tokens::Tone::Base) {
rgb
} else {
ground_step(rgb, th, t)
};
out.tones[i as usize] = c;
out.c256[i as usize] = cap_nearest(p, cap_lab(c), 16, 256);
}
out
}
}

/// The colour `Base` shows as, for mixing toward it: the terminal's where the ground follows it
/// and it has said, else the theme's.
pub(crate) fn ground_rgb(look: Look) -> u32 {
if look.ground.follow && let Some(value) = look.ground.rgb {
value
} else {
look.theme.tone(heme_ui_tokens::Tone::Base).rgb
}
}

/// The 24-bit RGB colour of a theme's hand-tuned xterm-256 index, kept as `Color.Rgb` on
/// `std.sys.ColorDepth.C256` so the encoder quantizes it against the active/pending palette while
/// reproducing the exact xterm index when that slot is untouched.
pub(crate) fn c256_color(idx: u8) -> Color {
hex_color(cap_rgb(idx as u32))
}

/// Surface `t` on a ground that follows the terminal, at the look's depth.
pub(crate) fn ground_tone(look: Look, t: heme_ui_tokens::Tone) -> Color {
let i = t.slot();
if i == 1 || look.depth == ColorDepth::C16 || look.depth == ColorDepth::Mono {
Color::Default
} else if matches!(look.ground.rgb, Some(_)) {
hex_color(look.ground.tones[i as usize])
} else {
let row = look.theme.tone(t);
if look.depth == ColorDepth::Truecolor {
hex_color(row.rgb)
} else {
c256_color(row.c256)
}
}
}

/// One number for everything of the ground a frame is drawn from.
pub(crate) fn ground_stamp(g: Ground) -> u32 {
let said: u32 = if let Some(value) = g.rgb {
0x1000000 | value
} else {
0
};
if g.follow {
0x2000000 | said
} else {
0
}
}

/// Appends `rgb:rr/gg/bb` for 24-bit `rgb` (used by OSC 4 and OSC 11).
pub(crate) fn write_rgb_hex(out: &mut Bytes, rgb: u32) {
rt::push_bytes(out, "rgb:".as_bytes());
rt::bytes::bytes_::push_hex(out, ((rgb >> 16) & 255) as u64, 2, Case::Lower);
rt::push_byte(out, 47);
rt::bytes::bytes_::push_hex(out, ((rgb >> 8) & 255) as u64, 2, Case::Lower);
rt::push_byte(out, 47);
rt::bytes::bytes_::push_hex(out, (rgb & 255) as u64, 2, Case::Lower);
}

/// `OSC 11 ; rgb:rr/gg/bb ST`: sets the terminal's background to `rgb`.
pub fn write_ground(out: &mut Bytes, rgb: u32) {
rt::push_bytes(out, "\u{1b}]11;".as_bytes());
write_rgb_hex(out, rgb);
rt::push_bytes(out, "\u{1b}\\".as_bytes());
}

// --- Dynamic palette mode (OSC 4) ---
// Palette mode: exact colours in 256-colour SGR. An app whose frame takes its colours from a fixed
// set (a ramp of up to 240) defines them with `palette_define`; the host sets the terminal's
// palette slots 16 and up to them with OSC 4 (`Host.set_palette`) and asks the last one back, and
// from the terminal's answer on, the encoder writes those colours as `38;5;n` and `48;5;n` (up to 8
// bytes) instead of `38;2;r;g;b` (up to 16). Any other colour stays truecolour.
//
// - Slots 0 to 15, which themes set and text uses, are never touched.
// - The slots are reset to the terminal's own colours (OSC 104) on quit, SIGTERM and a trap. A slot
//   another program had changed before (base16-shell sets 16 to 21) comes back as the terminal's
//   default, not as that program left it. SIGKILL leaves the slots set, as any palette change.
// - A terminal that ignores OSC 4, or doesn't answer the question, never confirms, so the encoder
//   keeps writing truecolour and the picture is exact either way: nothing is drawn in the wrong
//   colours while waiting or where palettes don't work.
/// The first palette slot palette mode sets, where the xterm grayscale ramp begins, and how many
/// slots palette mode may set.
pub(crate) const PALETTE_FIRST: u64 = 16;

pub(crate) const PALETTE_GRAY_FIRST: u64 = 232;

pub(crate) const PALETTE_SLOTS: u64 = 240;

/// Slots in `Encoder.pal_table`, which maps a colour to its slot: open addressing, twice the most
/// colours a palette holds.
pub(crate) const PALETTE_TABLE: u64 = 512;

pub(crate) fn tp_hash(rgb: u32) -> u64 {
((rgb as u64 * 0x9e3779b1) >> 23) & 511
}

/// Makes `colors` (24-bit RGB, in order) the encoder's palette: the first 240 distinct ones take
/// slots 16 and up; returns how many slots that is. The encoder writes truecolour until the
/// terminal confirms the palette (`palette_heard`), and stops using a previous palette now. Call it
/// before the first frame, or when the colours change (a new scene).
pub fn palette_define(e: &mut Encoder, colors: &[u32]) -> u64 {
if e.pal_table.len() as u64 != PALETTE_TABLE {
e.pal_table = vec![0; PALETTE_TABLE as usize];
} else {
e.pal_table.fill(0);
}
e.pal_colors.clear();
for i in 0..colors.len() as u64 {
let c: u32 = colors[i as usize] & 0xffffff;
if (e.pal_colors.len() as u64) < PALETTE_SLOTS && palette_slot(e, c) == 0 {
let slot: u64 = PALETTE_FIRST + e.pal_colors.len() as u64;
let h: u64 = {
let mut k: u64 = tp_hash(c);
loop {
if e.pal_table[k as usize] == 0 {
break k;
}
{
k = (k + 1) & (PALETTE_TABLE - 1);
continue;
};
}
};
e.pal_table[h as usize] = (1u64 << 40) | ((c as u64) << 8) | slot;
e.pal_colors.push(c);
}
}
let mut pending_changed: bool = false;
if !e.pal_colors.is_empty() {
let to: u64 = PALETTE_FIRST + e.pal_colors.len() as u64;
let next_pending: u64 = e.pal_pending_to.max(to.max(e.pal_set_to));
if next_pending != e.pal_pending_to {
e.pal_pending_to = next_pending;
palette_clear_cache(e);
pending_changed = true;
}
} else if e.pal_set_to > PALETTE_FIRST {
let next_pending: u64 = e.pal_pending_to.max(e.pal_set_to);
if next_pending != e.pal_pending_to {
e.pal_pending_to = next_pending;
palette_clear_cache(e);
pending_changed = true;
}
} else if (e.pal_wait.is_empty() || e.pal_reset_to > 0) && !e.pal_sent && (e.pal_pending_to > 0 || e.pal_on) {
palette_sync_quant(e);
pending_changed = true;
}
if e.pal_on || e.pal_sent || e.pal_set_to > PALETTE_FIRST || pending_changed || (e.depth == ColorDepth::C256 && !e.pal_colors.is_empty()) {
e.pal_dirty = true;
e.pen_known = false;
}
e.pal_on = false;
e.pal_sent = false;
e.pal_colors.len() as u64
}

/// The palette slot that holds 24-bit `rgb`, or 0 when the palette has none.
pub(crate) fn palette_slot(e: &Encoder, rgb: u32) -> u64 {
if e.pal_table.len() as u64 != PALETTE_TABLE {
0
} else {
let want: u64 = (1u64 << 40) | ((rgb as u64) << 8);
{
let (mut k, mut n): (u64, u64) = (tp_hash(rgb), 0);
loop {
let v: u64 = e.pal_table[k as usize];
if v == 0 || n == PALETTE_TABLE {
break 0;
}
if (v & !255) == want {
break v & 255;
}
{
(k, n) = ((k + 1) & (PALETTE_TABLE - 1), n + 1);
continue;
};
}
}
}
}

pub(crate) fn write_palette_body(e: &Encoder, out: &mut Bytes) {
let n: u64 = e.pal_colors.len() as u64;
rt::push_bytes(out, "\u{1b}]4".as_bytes());
for i in 0..n {
let c: u32 = e.pal_colors[i as usize];
rt::push_byte(out, 59);
rt::bytes::bytes_::push_u64(out, PALETTE_FIRST + i);
rt::push_byte(out, 59);
write_rgb_hex(out, c);
}
rt::push_bytes(out, "\u{1b}\\".as_bytes());
}

pub(crate) fn write_palette_query(slot: u64, out: &mut Bytes) {
rt::push_bytes(out, "\u{1b}]4;".as_bytes());
rt::bytes::bytes_::push_u64(out, slot);
rt::push_bytes(out, ";?\u{1b}\\".as_bytes());
}

/// OSC 4 setting every slot of the palette (`ESC ] 4 ; 16 ; rgb:rr/gg/bb ; 17 ; .. ST`), then
/// OSC 4 asking for the last slot back. Nothing for an empty palette or on `Mono` / `C16` depth.
pub fn write_palette(e: &Encoder, out: &mut Bytes) {
let n: u64 = e.pal_colors.len() as u64;
if n > 0 && e.depth != ColorDepth::Mono && e.depth != ColorDepth::C16 {
write_palette_body(e, out);
write_palette_query(PALETTE_FIRST + n - 1, out);
}
}

/// OSC 104 resetting slots `from` up to (not including) `to` to the terminal's own colours.
pub(crate) fn write_palette_reset(out: &mut Bytes, from: u64, to: u64) {
if to > from {
rt::push_bytes(out, "\u{1b}]104".as_bytes());
for s in from..to {
rt::push_byte(out, 59);
rt::bytes::bytes_::push_u64(out, s);
}
rt::push_bytes(out, "\u{1b}\\".as_bytes());
}
}

pub(crate) const PAL_WAIT_CAP: u64 = 16;

pub(crate) const CLEANUP_PROP_PALETTE: i32 = 3;

#[inline]
pub(crate) fn pal_probe_key(slot: u64, rgb: u32) -> u64 {
(slot << 32) | (rgb & 0xffffff) as u64
}

/// Records the active palette's tail probe as in flight, marking `pal_sent = true`, bounding the
/// queue to `PAL_WAIT_CAP`, and latching queued probe tracking (`pal_gen != 0`) when called directly
/// outside `Host.set_palette`.
pub(crate) fn palette_note_sent(e: &mut Encoder) {
let n: u64 = e.pal_colors.len() as u64;
if n == 0 {
return;
}
if e.pal_gen == 0 {
e.pal_gen = 1;
}
e.pal_sent = true;
let wlen: u64 = e.pal_wait.len() as u64;
if wlen >= PAL_WAIT_CAP {
rt::vec_::drop_front(&mut e.pal_wait, wlen - PAL_WAIT_CAP + 1);
}
e.pal_wait.push(pal_probe_key(PALETTE_FIRST + n - 1, e.pal_colors[(n - 1) as usize]));
}

/// Updates the C256 quantization table once `palette_heard` confirms the active palette,
/// restoring default xterm entries for any retired slots `PALETTE_FIRST + n .. 256`, and
/// invalidates `e.color_cache` so RGB lookups reflect the confirmed slots.
pub(crate) fn palette_sync_quant(e: &mut Encoder) {
let n: u64 = e.pal_colors.len() as u64;
let blen: u64 = e.palette.entries.len() as u64;
for i in 0..n {
let slot: u64 = PALETTE_FIRST + i;
if slot < blen {
e.palette.entries[slot as usize] = cap_lab(e.pal_colors[i as usize]);
}
}
let start_reset: u64 = PALETTE_FIRST + n;
let end_reset: u64 = blen.min(256);
if start_reset < end_reset {
for slot in start_reset..end_reset {
e.palette.entries[slot as usize] = cap_lab(cap_rgb(slot as u32));
}
}
e.pal_pending_to = 0;
palette_clear_cache(e);
}

pub(crate) fn palette_clear_cache(e: &mut Encoder) {
for i in 0..e.color_cache.len() as u64 {
e.color_cache[i as usize] = 0;
}
}

/// The terminal's answer to `write_palette`'s question turns palette mode on: its last slot holds
/// the colour that was set. Unrelated replies are ignored without draining pending queries; a
/// matching reply consumes itself and any earlier lost queries (FIFO) and enables palette mode
/// only when it matches the latest sent generation. Once a send has been recorded (`pal_gen != 0`),
/// an empty queue never confirms a palette, so duplicate or stale replies cannot latch an unsent
/// redefinition; encoder-only callers that never called `Host.set_palette` or `palette_note_sent`
/// (`pal_gen == 0`) still confirm on a matching tail slot.
pub(crate) fn palette_heard(e: &mut Encoder, ev: Event) {
if let Event::Palette { slot, rgb } = ev {
let rgb24: u32 = rgb & 0xffffff;
let n: u64 = e.pal_colors.len() as u64;
if !e.pal_wait.is_empty() {
let got: u64 = pal_probe_key(slot as u64, rgb24);
let mut hit: u64 = e.pal_wait.len() as u64;
for k in 0..e.pal_wait.len() as u64 {
if e.pal_wait[k as usize] == got {
hit = k;
break;
}
}
if hit >= e.pal_wait.len() as u64 {
return;
}
rt::vec_::drop_front(&mut e.pal_wait, hit + 1);
if e.pal_wait.is_empty() && e.pal_sent && n > 0 && slot as u64 == PALETTE_FIRST + n - 1 && rgb24 == e.pal_colors[(n - 1) as usize] {
e.pal_on = true;
e.pal_dirty = true;
e.pen_known = false;
palette_sync_quant(e);
}
} else if e.pal_gen == 0 && n > 0 && slot as u64 == PALETTE_FIRST + n - 1 && rgb24 == e.pal_colors[(n - 1) as usize] {
e.pal_on = true;
e.pal_dirty = true;
e.pen_known = false;
palette_sync_quant(e);
}
}
}

/// Whether `e` has an unsent dynamic palette to push or previously set slots to retire to empty.
pub(crate) fn palette_needs_sync(e: &Encoder) -> bool {
let n: u64 = e.pal_colors.len() as u64;
(n == 0 && e.pal_set_to > PALETTE_FIRST) || (n > 0 && !e.pal_sent && e.depth != ColorDepth::Mono && e.depth != ColorDepth::C16)
}

impl Host {
/// Sets the terminal's palette slots to `e`'s palette (resetting any retired slots when shrinking
/// before the tail query so both the wire and `SIGCONT` replay stay consistent) and asks the last
/// slot back, with each slot it sets reset on every exit, registered before the write. An empty
/// palette after a previous send retires all live slots via OSC 104, replaces the `SIGCONT` replay
/// body, resets the quantizer, cache, and `pal_pending_to`, and marks `pal_dirty`. Leaves C256
/// quantization untouched until `palette_heard` confirms OSC 4 for non-empty palettes. Returns
/// false when `h` is inactive or the terminal rejects the bytes, latching state only on success.
pub fn set_palette(&mut self, e: &mut Encoder) -> bool {
if !self.active {
return false;
}
let n: u64 = e.pal_colors.len() as u64;
let prev_set_to: u64 = e.pal_set_to;
let retire: bool = n == 0 && prev_set_to > PALETTE_FIRST;
if !retire && (n == 0 || e.depth == ColorDepth::Mono || e.depth == ColorDepth::C16) {
return true;
}
let to: u64 = PALETTE_FIRST + n;
let retired: u64 = if to < prev_set_to {
prev_set_to - to
} else {
0
};
let mut on = Bytes::with_capacity((n * 22 + retired * 4 + 40) as usize);
if n > 0 {
write_palette_body(e, &mut on);
}
if to < prev_set_to {
write_palette_reset(&mut on, to, prev_set_to);
}
if n > 0 {
write_palette_query(to - 1, &mut on);
}
let mut off = Bytes::with_capacity(((PALETTE_SLOTS + 2) * 4) as usize);
if to > e.pal_reset_to {
write_palette_reset(&mut off, e.pal_reset_to.max(PALETTE_FIRST), to);
}
let ok: bool = {
let allow_raw: i32 = if self.entered {
1
} else {
0
};
let rc: i32 = rt::os::term_exit_set_prop_for(self.out_fd, CLEANUP_PROP_PALETTE, allow_raw, &on, &off);
if rc == 0 {
self.owns_cleanup = true;
true
} else {
host_note_step_err(self, rc);
false
}
};
if ok {
e.pal_gen = if e.pal_gen == u64::MAX {
1
} else {
e.pal_gen + 1
};
e.pal_reset_to = e.pal_reset_to.max(to);
e.pal_dirty = true;
e.pen_known = false;
if retire {
e.pal_set_to = 0;
e.pal_on = false;
e.pal_sent = false;
palette_sync_quant(e);
} else {
e.pal_set_to = to;
e.pal_pending_to = e.pal_pending_to.max(to.max(prev_set_to));
palette_clear_cache(e);
e.pal_sent = true;
palette_note_sent(e);
}
}
ok
}
}
