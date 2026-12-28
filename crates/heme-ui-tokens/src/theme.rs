//! `pkg/ui_tokens/theme.blood`.
use crate::*;

/// Surface roles, darkest to most raised in the dark theme. `Inherit` paints nothing, so the
/// enclosing surface shows. Dim and hover are operations on these, not tones; `Selected` is one
/// quiet step up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
Inherit,
Sunken,
Base,
Raised,
Overlay,
Selected,
}
rt::shown_piece!(Tone);
impl std::fmt::Display for Tone {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Tone::Inherit => f.write_str("Tone.Inherit"),
Tone::Sunken => f.write_str("Tone.Sunken"),
Tone::Base => f.write_str("Tone.Base"),
Tone::Raised => f.write_str("Tone.Raised"),
Tone::Overlay => f.write_str("Tone.Overlay"),
Tone::Selected => f.write_str("Tone.Selected"),
}
}
}
impl rt::Hash for Tone {
fn hash(&self) -> u64 {
match self {
Tone::Inherit => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Tone::Sunken => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Tone::Base => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Tone::Raised => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Tone::Overlay => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Tone::Selected => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Code token roles. Each borrows an ink's colour (`Tok.ink`), never a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tok {
Plain,
Keyword,
Type,
Literal,
Str,
Comment,
}
rt::shown_piece!(Tok);
impl std::fmt::Display for Tok {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Tok::Plain => f.write_str("Tok.Plain"),
Tok::Keyword => f.write_str("Tok.Keyword"),
Tok::Type => f.write_str("Tok.Type"),
Tok::Literal => f.write_str("Tok.Literal"),
Tok::Str => f.write_str("Tok.Str"),
Tok::Comment => f.write_str("Tok.Comment"),
}
}
}
impl rt::Hash for Tok {
fn hash(&self) -> u64 {
match self {
Tok::Plain => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Tok::Keyword => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Tok::Type => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Tok::Literal => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Tok::Str => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Tok::Comment => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// Text treatments: the theme decides colour, weight and slant per role. `Title` is `Text` in
/// bold; there are three greys (`Text`, `Quiet`, `Faint`) and one accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ink {
Title,
Text,
Quiet,
Faint,
Accent,
Link,
Ok,
Warn,
Danger,
Code(Tok),
}
rt::shown_piece!(Ink);
impl std::fmt::Display for Ink {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Ink::Title => f.write_str("Ink.Title"),
Ink::Text => f.write_str("Ink.Text"),
Ink::Quiet => f.write_str("Ink.Quiet"),
Ink::Faint => f.write_str("Ink.Faint"),
Ink::Accent => f.write_str("Ink.Accent"),
Ink::Link => f.write_str("Ink.Link"),
Ink::Ok => f.write_str("Ink.Ok"),
Ink::Warn => f.write_str("Ink.Warn"),
Ink::Danger => f.write_str("Ink.Danger"),
Ink::Code(v0) => write!(f, "Ink.Code {{ tok: {} }}", v0),
}
}
}
impl rt::Hash for Ink {
fn hash(&self) -> u64 {
match self {
Ink::Title => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Text => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Quiet => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Faint => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Accent => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Link => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Ok => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Warn => (0xcbf2_9ce4_8422_2325u64 ^ 7).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Danger => (0xcbf2_9ce4_8422_2325u64 ^ 8).wrapping_mul(0x0000_0100_0000_01b3),
Ink::Code(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 9).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}

/// An ink with only the terminal's 16 colours: its own foreground, dimmed (SGR 2), or ANSI
/// colour `n`. Never a palette grey: bright black is the background in Solarized dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pen16 {
Default,
Dim,
Ansi { n: u8, bold: bool },
}
rt::shown_piece!(Pen16);
impl std::fmt::Display for Pen16 {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Pen16::Default => f.write_str("Pen16.Default"),
Pen16::Dim => f.write_str("Pen16.Dim"),
Pen16::Ansi { n: v0, bold: v1 } => write!(f, "Pen16.Ansi {{ n: {}, bold: {} }}", v0, v1),
}
}
}

/// One surface, designed in OKLCH (`l`, `c`, `h` in degrees) and stored with the colour each
/// terminal depth draws: `rgb` is the OKLCH colour rounded to sRGB bytes, `c256` an xterm grey
/// by rank. With 16 colours every ground is the terminal's own and never reversed; a selected
/// row is marked in `Accent` and bold text.
#[derive(Clone, Copy, Debug)]
pub struct ToneRow {
pub l: f32,
pub c: f32,
pub h: f32,
pub rgb: u32,
pub c256: u8,
}

/// One ink, with its columns as for `ToneRow` and the weight and slant every depth draws.
#[derive(Clone, Copy, Debug)]
pub struct InkRow {
pub l: f32,
pub c: f32,
pub h: f32,
pub rgb: u32,
pub c256: u8,
pub c16: Pen16,
pub bold: bool,
pub italic: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Theme {
Dark,
Light,
}

/// One neutral hue (h 255) with surfaces ΔL 0.03 apart, at 256 colours the greys 232 to 236.
pub const DARK_TONES: [ToneRow; 5] = [ToneRow { l: 0.148, c: 0.010, h: 255.0, rgb: 0x080b0f, c256: 232 }, ToneRow { l: 0.180, c: 0.010, h: 255.0, rgb: 0x0f1216, c256: 233 }, ToneRow { l: 0.212, c: 0.011, h: 255.0, rgb: 0x15191e, c256: 234 }, ToneRow { l: 0.245, c: 0.012, h: 255.0, rgb: 0x1d2126, c256: 235 }, ToneRow { l: 0.278, c: 0.016, h: 255.0, rgb: 0x232930, c256: 236 }];

/// Text, Quiet, Faint, Accent (Blood red), Link, then Ok, Warn and Danger at one lightness.
pub const DARK_INKS: [InkRow; 8] = [InkRow { l: 0.910, c: 0.008, h: 255.0, rgb: 0xdee2e7, c256: 254, c16: Pen16::Default, bold: false, italic: false }, InkRow { l: 0.700, c: 0.012, h: 255.0, rgb: 0x9a9fa6, c256: 247, c16: Pen16::Dim, bold: false, italic: false }, InkRow { l: 0.570, c: 0.012, h: 255.0, rgb: 0x73787f, c256: 244, c16: Pen16::Dim, bold: false, italic: false }, InkRow { l: 0.660, c: 0.170, h: 25.0, rgb: 0xe8605b, c256: 167, c16: Pen16::Ansi { n: 1, bold: false }, bold: false, italic: false }, InkRow { l: 0.780, c: 0.085, h: 255.0, rgb: 0x93baed, c256: 110, c16: Pen16::Ansi { n: 4, bold: false }, bold: false, italic: false }, InkRow { l: 0.780, c: 0.120, h: 150.0, rgb: 0x7ccd8e, c256: 114, c16: Pen16::Ansi { n: 2, bold: true }, bold: false, italic: false }, InkRow { l: 0.780, c: 0.120, h: 80.0, rgb: 0xe0ae57, c256: 179, c16: Pen16::Ansi { n: 3, bold: true }, bold: false, italic: false }, InkRow { l: 0.780, c: 0.120, h: 25.0, rgb: 0xfb9890, c256: 210, c16: Pen16::Ansi { n: 1, bold: true }, bold: false, italic: false }];

/// The dark ladder mirrored: the sunken code pane is the lightest, each raise steps down.
pub const LIGHT_TONES: [ToneRow; 5] = [ToneRow { l: 1.000, c: 0.000, h: 255.0, rgb: 0xffffff, c256: 231 }, ToneRow { l: 0.975, c: 0.006, h: 255.0, rgb: 0xf4f7fb, c256: 255 }, ToneRow { l: 0.950, c: 0.008, h: 255.0, rgb: 0xebeff4, c256: 254 }, ToneRow { l: 0.925, c: 0.010, h: 255.0, rgb: 0xe2e7ed, c256: 253 }, ToneRow { l: 0.890, c: 0.016, h: 255.0, rgb: 0xd4dbe5, c256: 252 }];

/// Warn's chroma is 0.10 where Ok and Danger are 0.11: amber at L 0.47 leaves sRGB above that.
pub const LIGHT_INKS: [InkRow; 8] = [InkRow { l: 0.250, c: 0.012, h: 255.0, rgb: 0x1e2227, c256: 235, c16: Pen16::Default, bold: false, italic: false }, InkRow { l: 0.440, c: 0.012, h: 255.0, rgb: 0x4e5359, c256: 239, c16: Pen16::Dim, bold: false, italic: false }, InkRow { l: 0.570, c: 0.012, h: 255.0, rgb: 0x73787f, c256: 242, c16: Pen16::Dim, bold: false, italic: false }, InkRow { l: 0.540, c: 0.190, h: 25.0, rgb: 0xc52b30, c256: 160, c16: Pen16::Ansi { n: 1, bold: false }, bold: false, italic: false }, InkRow { l: 0.480, c: 0.130, h: 255.0, rgb: 0x215da5, c256: 24, c16: Pen16::Ansi { n: 4, bold: false }, bold: false, italic: false }, InkRow { l: 0.470, c: 0.110, h: 150.0, rgb: 0x206b38, c256: 22, c16: Pen16::Ansi { n: 2, bold: true }, bold: false, italic: false }, InkRow { l: 0.470, c: 0.100, h: 70.0, rgb: 0x7e4f04, c256: 58, c16: Pen16::Ansi { n: 3, bold: true }, bold: false, italic: false }, InkRow { l: 0.470, c: 0.110, h: 25.0, rgb: 0x8e3e3a, c256: 124, c16: Pen16::Ansi { n: 1, bold: true }, bold: false, italic: false }];

impl Tok {
/// The ink a token borrows its colour from.
pub fn ink(self) -> Ink {
match self {
Tok::Plain => Ink::Text,
Tok::Keyword | Tok::Type => Ink::Link,
Tok::Literal => Ink::Warn,
Tok::Str => Ink::Ok,
Tok::Comment => Ink::Quiet,
}
}
}

/// The tones in the order of the tone tables' rows: `TONE_SLOTS[t.slot()]` is `t` for each.
pub const TONE_SLOTS: [Tone; 5] = [Tone::Sunken, Tone::Base, Tone::Raised, Tone::Overlay, Tone::Selected];

impl Tone {
/// A tone's row in `DARK_TONES` and `LIGHT_TONES`, the one numbering of surfaces (a terminal's
/// ground keeps its own colours by it). `Inherit` is `Base`'s row, the surface at the root.
pub fn slot(self) -> u64 {
match self {
Tone::Sunken => 0,
Tone::Inherit | Tone::Base => 1,
Tone::Raised => 2,
Tone::Overlay => 3,
Tone::Selected => 4,
}
}
}

impl Ink {
/// An ink's row in `DARK_INKS` and `LIGHT_INKS`. `Title` is `Text`'s row and a code token is the
/// row of the ink it borrows.
pub fn row(self) -> u64 {
match self {
Ink::Quiet => 1,
Ink::Faint => 2,
Ink::Accent => 3,
Ink::Link => 4,
Ink::Ok => 5,
Ink::Warn => 6,
Ink::Danger => 7,
Ink::Text | Ink::Title => 0,
Ink::Code(tok) => Ink::row(tok.ink()),
}
}
}

impl Theme {
/// `Inherit` resolves to `Base`, the surface that shows at the root.
pub fn tone(self, t: Tone) -> ToneRow {
let row: u64 = t.slot();
match self {
Theme::Dark => DARK_TONES[row as usize],
Theme::Light => LIGHT_TONES[row as usize],
}
}
}

impl Theme {
/// `Title` is `Text` in bold; a code token is the ink it borrows, keywords bold, comments italic.
pub fn ink(self, i: Ink) -> InkRow {
match i {
Ink::Title => treated(self, Ink::Text, true, false),
Ink::Code(tok) => treated(self, tok.ink(), matches!(tok, Tok::Keyword), matches!(tok, Tok::Comment)),
_ => treated(self, i, false, false),
}
}
}

pub(crate) fn treated(th: Theme, base: Ink, bold: bool, italic: bool) -> InkRow {
let row: u64 = base.row();
let r = match th {
Theme::Dark => DARK_INKS[row as usize],
Theme::Light => LIGHT_INKS[row as usize],
};
InkRow { bold, italic, ..r }
}

/// Color token identifier used by `TextStyle.color`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TokColor {
pub ix: u16,
}
rt::shown_piece!(TokColor);
impl std::fmt::Display for TokColor {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TokColor {{ ix: {} }}", self.ix)
}
}
impl rt::Hash for TokColor {
fn hash(&self) -> u64 {
(0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ix)).wrapping_mul(0x0000_0100_0000_01b3)
}
}

/// Canonical ink color tokens.
pub const TOK_INK_TEXT: TokColor = TokColor { ix: 5 };

pub const TOK_INK_QUIET: TokColor = TokColor { ix: 6 };

pub const TOK_INK_FAINT: TokColor = TokColor { ix: 7 };

pub const TOK_INK_ACCENT: TokColor = TokColor { ix: 8 };

pub const TOK_INK_LINK: TokColor = TokColor { ix: 9 };

pub const TOK_INK_OK: TokColor = TokColor { ix: 10 };

pub const TOK_INK_WARN: TokColor = TokColor { ix: 11 };

pub const TOK_INK_DANGER: TokColor = TokColor { ix: 12 };

/// Semantic font slot for styled text runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FontSlot {
Ui,
Display,
Mono,
Numeric,
Serif,
App(u8),
}
rt::shown_piece!(FontSlot);
impl std::fmt::Display for FontSlot {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
FontSlot::Ui => f.write_str("FontSlot.Ui"),
FontSlot::Display => f.write_str("FontSlot.Display"),
FontSlot::Mono => f.write_str("FontSlot.Mono"),
FontSlot::Numeric => f.write_str("FontSlot.Numeric"),
FontSlot::Serif => f.write_str("FontSlot.Serif"),
FontSlot::App(v0) => write!(f, "FontSlot.App {{ 0: {} }}", v0),
}
}
}
impl rt::Hash for FontSlot {
fn hash(&self) -> u64 {
match self {
FontSlot::Ui => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Display => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Mono => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Numeric => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::Serif => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
FontSlot::App(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3) ^ rt::Hash::hash(v0)).wrapping_mul(0x0000_0100_0000_01b3),
}
}
}
