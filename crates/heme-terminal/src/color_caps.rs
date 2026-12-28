//! `pkg/terminal/color_caps.blood`.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDepth {
Mono,
C16,
C256,
Truecolor,
}
rt::shown_piece!(ColorDepth);
impl std::fmt::Display for ColorDepth {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ColorDepth::Mono => f.write_str("ColorDepth.Mono"),
ColorDepth::C16 => f.write_str("ColorDepth.C16"),
ColorDepth::C256 => f.write_str("ColorDepth.C256"),
ColorDepth::Truecolor => f.write_str("ColorDepth.Truecolor"),
}
}
}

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

/// Parses a terminal emulator name (from XTVERSION or `TERM_PROGRAM`, ASCII case-insensitive).
pub fn term_kind_from_name(name: &str) -> Kind {
match name.len() as u64 {
3 => if name.eq_ignore_ascii_case("vte") {
Kind::Vte
} else {
Kind::Unknown
},
4 => if name.eq_ignore_ascii_case("foot") {
Kind::Foot
} else if name.eq_ignore_ascii_case("tmux") {
Kind::Tmux
} else if name.eq_ignore_ascii_case("rxvt") {
Kind::Rxvt
} else {
Kind::Unknown
},
5 => if name.eq_ignore_ascii_case("kitty") {
Kind::Kitty
} else if name.eq_ignore_ascii_case("xterm") {
Kind::XTerm
} else if name.eq_ignore_ascii_case("urxvt") {
Kind::Rxvt
} else {
Kind::Unknown
},
6 => if name.eq_ignore_ascii_case("iterm2") {
Kind::ITerm2
} else if name.eq_ignore_ascii_case("screen") {
Kind::Screen
} else if name.eq_ignore_ascii_case("zellij") {
Kind::Zellij
} else if name.eq_ignore_ascii_case("vscode") {
Kind::VSCode
} else {
Kind::Unknown
},
7 => if name.eq_ignore_ascii_case("ghostty") {
Kind::Ghostty
} else if name.eq_ignore_ascii_case("wezterm") {
Kind::WezTerm
} else if name.eq_ignore_ascii_case("konsole") {
Kind::Konsole
} else {
Kind::Unknown
},
8 => if name.eq_ignore_ascii_case("xterm.js") {
Kind::XTermJs
} else {
Kind::Unknown
},
9 => if name.eq_ignore_ascii_case("iterm.app") {
Kind::ITerm2
} else if name.eq_ignore_ascii_case("alacritty") {
Kind::Alacritty
} else {
Kind::Unknown
},
10 => if name.eq_ignore_ascii_case("libghostty") {
Kind::Libghostty
} else {
Kind::Unknown
},
14 => if name.eq_ignore_ascii_case("apple_terminal") {
Kind::AppleTerminal
} else {
Kind::Unknown
},
16 => if name.eq_ignore_ascii_case("windows_terminal") {
Kind::WindowsTerminal
} else if name.eq_ignore_ascii_case("windows terminal") {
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
if matches!(kind, Kind::Kitty) {
NotifyProto::Osc99
} else if matches!(kind, Kind::Ghostty) || matches!(kind, Kind::Foot) || matches!(kind, Kind::WezTerm) || matches!(kind, Kind::WindowsTerminal) {
NotifyProto::Osc777
} else if matches!(kind, Kind::ITerm2) {
NotifyProto::Osc9
} else {
NotifyProto::None
}
}

pub(crate) fn cap_parse_u16_at(s: &str, at: &mut u64) -> Option<u16> {
let n: u64 = s.len() as u64;
let start: u64 = *at;
let mut acc: u64 = 0;
while *at < n {
let b: u8 = s.as_bytes()[*at as usize];
if b < 48 || b > 57 {
break;
}
if acc < 65535 {
acc = acc * 10 + (b - 48) as u64;
if acc > 65535 {
acc = 65535;
}
}
*at = *at + 1;
}
if *at == start {
None
} else {
Some(acc as u16)
}
}

/// Parses `[next-]major[.minor[.patch]]` from a version string, ignoring trailing suffixes such as `a` or `-rc`.
/// Rejects unrelated prefixes like `openbsd-7.8`.
pub fn parse_version_triple(s: &str) -> (u16, u16, u16) {
let mut at: u64 = 0;
if s.starts_with("next-") {
at = 5;
}
let maj: u16 = match cap_parse_u16_at(s, &mut at) {
Some(value) => value,
None => return (0, 0, 0),
};
let mut min: u16 = 0;
let mut pat: u16 = 0;
if at < s.len() as u64 && s.as_bytes()[at as usize] == b'.' {
at = at + 1;
if let Some(value) = cap_parse_u16_at(s, &mut at) {
min = value;
}
if at < s.len() as u64 && s.as_bytes()[at as usize] == b'.' {
at = at + 1;
if let Some(value) = cap_parse_u16_at(s, &mut at) {
pat = value;
}
}
}
(maj, min, pat)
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
}

/// Sentinel for `Caps.mode_2027` before any valid DECRPM 2027 reply (0..=4) is received.
pub(crate) const MODE_2027_UNKNOWN: u8 = 255;

#[derive(Clone, Copy, Debug)]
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
/// True when `kind` / `ver_*` came from an XTVERSION reply rather than inherited env vars.
pub from_xtversion: bool,
/// True when running under SSH or mosh (inherited local terminal env vars are untrusted).
pub remote: bool,
/// True when running inside GNU screen without an explicit truecolor override.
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
}

pub(crate) fn cap_parse_bool_override(val: &Option<Str>) -> Option<bool> {
match val {
None => None,
Some(value) => {
if value == "0" || value.eq_ignore_ascii_case("false") || value.eq_ignore_ascii_case("off") {
Some(false)
} else {
Some(true)
}
},
}
}

pub(crate) fn cap_is_true_flag(val: &Option<Str>) -> bool {
match val {
Some(value) => value == "1" || value.eq_ignore_ascii_case("true"),
None => false,
}
}

pub(crate) fn cap_kind_width_class(c: Caps) -> u8 {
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

impl Caps {
/// Computes the active `WidthMethod` from overrides, multiplexer, DECRPM 2027, and terminal identity.
pub fn select_width_method(self) -> heme_ui_tokens::WidthMethod {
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
/// Updates `c` in place from an inbound terminal capability event (XTVERSION, DECRPM 2027, or Truecolor).
/// Returns `true` when a visible capability (`color`, `glyphs`, `osc8`, `bce`, `width_method`, or `explicit_cursor_pos`) changed.
pub fn apply_event(&mut self, ev: Event) -> bool {
let mut changed: bool = false;
match ev {
Event::TermVersion { kind, major, minor, patch: _ } => {
self.kind = kind;
self.ver_major = major;
self.ver_minor = minor;
self.from_xtversion = true;
if matches!(kind, Kind::Tmux) {
self.mux = Mux::Tmux;
self.in_screen = false;
if !self.explicit_cursor_pos {
self.explicit_cursor_pos = true;
changed = true;
}
} else if matches!(kind, Kind::Zellij) {
self.mux = Mux::Zellij;
self.in_screen = false;
} else if matches!(kind, Kind::Screen) {
self.mux = Mux::Screen;
self.in_screen = true;
if self.bce {
self.bce = false;
changed = true;
}
if !self.explicit_cursor_pos {
self.explicit_cursor_pos = true;
changed = true;
}
if !self.force_truecolor && self.color == ColorDepth::Truecolor {
self.color = ColorDepth::C256;
changed = true;
}
} else if matches!(kind, Kind::Alacritty) {
if !self.explicit_cursor_pos {
self.explicit_cursor_pos = true;
changed = true;
}
} else if matches!(kind, Kind::VSCode) {
self.kitty_keyboard = false;
}
if !matches!(kind, Kind::Unknown) {
let known_osc: bool = term_kind_supports_octants(kind);
let want_osc8: bool = match self.force_hyperlink {
Some(value) => value,
None => known_osc,
};
if self.osc8 != want_osc8 {
self.osc8 = want_osc8;
changed = true;
}
self.osc52 = known_osc || self.in_screen;
if self.rep != known_osc {
self.rep = known_osc;
changed = true;
}
if !self.glyph_override {
let want_gl: Glyphs = if known_osc {
Glyphs::Octant
} else {
Glyphs::Block
};
if self.glyphs != want_gl {
self.glyphs = want_gl;
changed = true;
}
}
self.notify = term_kind_notify(kind);
}
let wm: heme_ui_tokens::WidthMethod = self.select_width_method();
if wm != self.width_method {
self.width_method = wm;
changed = true;
}
},
Event::Mode { mode, value } => {
if mode == 2027 && value <= 4 {
self.mode_2027 = value;
self.grapheme_clusters = value == 1 || value == 2 || value == 3;
let wm: heme_ui_tokens::WidthMethod = self.select_width_method();
if wm != self.width_method {
self.width_method = wm;
changed = true;
}
}
},
Event::Truecolor => {
// GNU screen drops 24-bit SGR unless explicitly enabled; ignore XTGETTCAP truecolor inside screen.
if (!self.in_screen || self.force_truecolor) && self.color != ColorDepth::Mono && self.color != ColorDepth::Truecolor {
self.color = ColorDepth::Truecolor;
changed = true;
}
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

/// Terminal capabilities resolved from an explicit `Env` snapshot, applying terminal- and
/// multiplexer-specific quirks (GNU screen 256-color cap, SSH/mosh identity isolation, tmux/Zellij
/// precedence, VS Code Kitty disable, and initial `WidthMethod`).
pub fn caps_from_term_env(env: &Env) -> Caps {
let in_screen: bool = env.has_sty || (!env.has_tmux && !env.has_zellij && env.term_name.starts_with("screen"));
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
let prog: Option<Str> = if env.remote {
None
} else {
env.program.clone()
};
let prog_ver: &str = if env.remote {
""
} else {
env.program_version.as_deref().unwrap_or("")
};
let mut kind: Kind = match &prog {
Some(value) => term_kind_from_name(value),
None => Kind::Unknown,
};
let (mut vmaj, mut vmin, _vpat) = if matches!(kind, Kind::Unknown) {
(0u16, 0u16, 0u16)
} else {
parse_version_triple(prog_ver)
};
let mut mux: Mux = Mux::None;
let mut explicit_pos: bool = false;
if !env.remote && env.has_tmux {
mux = Mux::Tmux;
explicit_pos = true;
if matches!(kind, Kind::Unknown) {
kind = Kind::Tmux;
vmaj = 0;
vmin = 0;
}
} else if !env.remote && env.has_zellij {
mux = Mux::Zellij;
if !matches!(kind, Kind::Zellij) {
vmaj = 0;
vmin = 0;
}
kind = Kind::Zellij;
} else if in_screen {
mux = Mux::Screen;
explicit_pos = true;
if matches!(kind, Kind::Unknown) {
kind = Kind::Screen;
vmaj = 0;
vmin = 0;
}
} else if !env.remote && env.term_name.starts_with("tmux") {
mux = Mux::Tmux;
explicit_pos = true;
}
if !env.remote && (env.term_name.contains("alacritty") || env.has_alacritty || matches!(kind, Kind::Alacritty)) {
explicit_pos = true;
}
let xterm_or_empty: bool = env.term_name.is_empty() || env.term_name.starts_with("xterm");
let is_kitty_term: bool = env.term_name.starts_with("xterm-kitty") || env.term_name.starts_with("kitty");
let term_matches_kind: bool = match kind {
Kind::Ghostty | Kind::Libghostty => env.term_name.starts_with("ghostty"),
Kind::Kitty => is_kitty_term,
Kind::WezTerm => env.term_name.starts_with("wezterm"),
Kind::ITerm2 => env.term_name.starts_with("iterm"),
_ => false,
};
if !xterm_or_empty && !term_matches_kind && (matches!(kind, Kind::Ghostty) || matches!(kind, Kind::Libghostty) || matches!(kind, Kind::Kitty) || matches!(kind, Kind::WezTerm) || matches!(kind, Kind::ITerm2) || matches!(kind, Kind::VSCode) || matches!(kind, Kind::AppleTerminal)) {
// TERM identifies the innermost terminal; ignore an inherited TERM_PROGRAM from an outer terminal.
kind = Kind::Unknown;
vmaj = 0;
vmin = 0;
}
let has_prog: bool = matches!(prog, Some(_));
let env_wcwidth: bool = !env.remote && (env.has_termux || env.has_vhs || env.term_name.starts_with("alacritty") || env.term_name.starts_with("rxvt") || (xterm_or_empty && (matches!(kind, Kind::VSCode) || matches!(kind, Kind::AppleTerminal) || (!has_prog && !env.has_konsole && (env.has_vte || env.has_xterm || env.has_alacritty)))));
let env_grapheme: bool = !env.remote && (is_kitty_term || matches!(kind, Kind::Kitty) || matches!(kind, Kind::ITerm2));
let known_osc: bool = env.term_name != "dumb" && !env.remote && term_kind_supports_octants(kind);
let osc8: bool = match env.force_hyperlink {
Some(value) => value,
None => known_osc,
};
let notify: NotifyProto = if env.remote {
NotifyProto::None
} else if env.has_wt_session {
NotifyProto::Osc777
} else {
term_kind_notify(kind)
};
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
}, glyph_override: specified || env.term_name == "dumb", osc8, osc52: known_osc || in_screen, rep: known_osc, bce: !in_screen, mux, kind, ver_major: vmaj, ver_minor: vmin, remote: env.remote, in_screen, env_tmux_inner: env.has_sty || env.has_zellij, env_wcwidth_hint: env_wcwidth, env_grapheme_hint: env_grapheme, kitty_keyboard: !matches!(kind, Kind::VSCode), explicit_cursor_pos: explicit_pos, force_width: env.force_width, notify, force_truecolor: env.force_truecolor, force_hyperlink: env.force_hyperlink, grapheme_clusters: false, from_xtversion: false, mode_2027: MODE_2027_UNKNOWN, width_method: heme_ui_tokens::WidthMethod::Unicode };
c.width_method = c.select_width_method();
c
}

pub fn caps_for(term_name: &str, colorterm: &str, glyph: &Option<Str>, program: &Option<Str>) -> Caps {
caps_for_env(term_name, colorterm, glyph, program, false)
}

pub(crate) fn cap_clone_opt_str(s: &Option<Str>) -> Option<Str> {
match s {
Some(value) => Some(rt::owned(&value)),
None => None,
}
}

/// Terminal capabilities from environment values plus whether `NO_COLOR` disables colour.
pub fn caps_for_env(term_name: &str, colorterm: &str, glyph: &Option<Str>, program: &Option<Str>, no_color: bool) -> Caps {
caps_from_term_env(&Env { term_name: rt::owned(&term_name), colorterm: rt::owned(&colorterm), glyph: cap_clone_opt_str(glyph), program: cap_clone_opt_str(program), no_color, program_version: None, has_tmux: false, has_sty: false, has_zellij: false, has_wt_session: false, remote: false, has_vhs: false, has_vte: false, has_xterm: false, has_konsole: false, has_termux: false, has_alacritty: false, force_hyperlink: None, force_truecolor: false, force_width: None })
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

/// Terminal capabilities read from the shell environment (`NO_COLOR` non-empty selects
/// `ColorDepth.Mono`).
pub fn caps_from_env() -> Caps {
let fw: Option<heme_ui_tokens::WidthMethod> = if cap_env_present("BLOOD_TERM_NOZWJ") || cap_env_present("OPENTUI_FORCE_NOZWJ") {
Some(heme_ui_tokens::WidthMethod::NoZwj)
} else if cap_env_present("BLOOD_TERM_UNICODE") || cap_env_present("OPENTUI_FORCE_UNICODE") {
Some(heme_ui_tokens::WidthMethod::Unicode)
} else if cap_env_present("BLOOD_TERM_WCWIDTH") || cap_env_present("OPENTUI_FORCE_WCWIDTH") {
Some(heme_ui_tokens::WidthMethod::Wcwidth)
} else {
None
};
let remote: bool = cap_env_present("SSH_CONNECTION") || cap_env_present("SSH_CLIENT") || cap_env_present("SSH_TTY") || cap_env_present("MOSH_CONNECTION");
let force_tc: bool = cap_is_true_flag(&rt::sys::env::var("OPENTUI_FORCE_TRUECOLOR")) || cap_is_true_flag(&rt::sys::env::var("BLOOD_TERM_TRUECOLOR"));
caps_from_term_env(&Env { term_name: rt::sys::env::var("TERM").unwrap_or_default(), colorterm: rt::sys::env::var("COLORTERM").unwrap_or_default(), glyph: rt::sys::env::var("BLOOD_TERM_GLYPHS"), program: rt::sys::env::var("TERM_PROGRAM"), program_version: rt::sys::env::var("TERM_PROGRAM_VERSION"), no_color: cap_env_nonempty("NO_COLOR"), has_tmux: cap_env_nonempty("TMUX"), has_sty: cap_env_present("STY"), has_zellij: cap_env_present("ZELLIJ") || cap_env_present("ZELLIJ_SESSION_NAME") || cap_env_present("ZELLIJ_PANE_ID"), has_wt_session: cap_env_present("WT_SESSION"), remote, has_vhs: cap_env_present("VHS_RECORD"), has_vte: cap_env_present("VTE_VERSION"), has_xterm: cap_env_present("XTERM_VERSION"), has_konsole: cap_env_present("KONSOLE_VERSION"), has_termux: cap_env_present("TERMUX_VERSION"), has_alacritty: cap_env_present("ALACRITTY_SOCKET") || cap_env_present("ALACRITTY_LOG"), force_hyperlink: cap_parse_bool_override(&rt::sys::env::var("FORCE_HYPERLINK")), force_truecolor: force_tc, force_width: fw })
}

/// The look `caps` describes on `theme`: its colour depth, OSC 8 links, background-erase support,
/// explicit-cursor-position preference, and active grapheme width method.
pub fn look_from_caps(c: Caps, theme: heme_ui_tokens::Theme) -> Look {
Look { theme, depth: c.color, links: c.osc8, bce: c.bce, glyphs: c.glyphs, glyph_override: c.glyph_override, explicit_cursor_pos: c.explicit_cursor_pos, width_method: c.width_method, block_truecolor: c.in_screen && !c.force_truecolor, force_truecolor: c.force_truecolor, force_hyperlink: c.force_hyperlink, undercurl: false, hover: None, ground: Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }
}

/// No visible probe, every question on: today's behaviour.
pub fn write_caps_probe(out: &mut Bytes) {
write_caps_probe_options(out, HostOptions { mouse: true, kitty: true, probes: true, inline: 0 });
}

/// No visible probe. The capability queries (XTGETTCAP RGB, XTVERSION, OSC 11, and DECRQM, with
/// pixel mouse only under `mouse`) under `probes`; the guard's probe (sync under `probes`, Kitty
/// keyboard flags under `kitty`, then DA1) last.
pub fn write_caps_probe_options(out: &mut Bytes, opts: HostOptions) {
if opts.probes {
rt::push_bytes(out, "\u{1b}P+q524742\u{1b}\\".as_bytes());
rt::push_bytes(out, "\u{1b}[>q\u{1b}]11;?\u{1b}\\".as_bytes());
rt::push_bytes(out, "\u{1b}[?2031$p\u{1b}[?2027$p".as_bytes());
if opts.mouse {
rt::push_bytes(out, "\u{1b}[?1016$p".as_bytes());
}
}
write_probe_options(out, opts);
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
/// `ColorDepth.C256` so the encoder quantizes it against the active/pending palette while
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
