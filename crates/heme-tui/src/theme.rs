//! `pkg/tui/theme.blood`.
use crate::*;

/// Packed text pen (color + `ui.tokens.ATTR_*` bits) pre-resolved for the terminal's color depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InkPen {
pub foreground: heme_ui_tokens::PackedColor,
pub attributes: u16,
}
rt::shown_piece!(InkPen);
impl std::fmt::Display for InkPen {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "InkPen {{ foreground: {}, attributes: {} }}", rt::Shown(&self.foreground), self.attributes)
}
}

/// Resolved semantic surface and ink colors for one `(ui.tokens.Theme, std.sys.ColorDepth)` pair.
#[derive(Clone, Debug)]
pub struct Theme {
pub sunken: heme_ui_tokens::PackedColor,
pub base: heme_ui_tokens::PackedColor,
pub raised: heme_ui_tokens::PackedColor,
pub overlay: heme_ui_tokens::PackedColor,
pub selected: heme_ui_tokens::PackedColor,
pub text: InkPen,
pub title: InkPen,
pub quiet: InkPen,
pub faint: InkPen,
pub accent: InkPen,
pub link: InkPen,
pub ok: InkPen,
pub warn: InkPen,
pub danger: InkPen,
pub border: heme_ui_tokens::PackedColor,
pub border_focus: heme_ui_tokens::PackedColor,
pub depth: ColorDepth,
pub mode: heme_ui_tokens::Theme,
}

pub(crate) fn theme_tone(mode: heme_ui_tokens::Theme, depth: ColorDepth, t: heme_ui_tokens::Tone, ground: heme_terminal::Ground) -> heme_ui_tokens::PackedColor {
heme_ui_tokens::PackedColor::from_raw(heme_terminal::pack_color(heme_terminal::tone_color(heme_terminal::Look { theme: mode, depth, ground, undercurl: false, links: false, bce: true, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None }, t)))
}

pub(crate) fn theme_ink(mode: heme_ui_tokens::Theme, depth: ColorDepth, ink: heme_ui_tokens::Ink) -> InkPen {
let pen = heme_terminal::ink_pen(heme_terminal::Look { theme: mode, depth, undercurl: false, links: false, bce: true, glyphs: heme_terminal::Glyphs::Octant, glyph_override: false, explicit_cursor_pos: false, width_method: heme_ui_tokens::WidthMethod::Unicode, block_truecolor: false, force_truecolor: false, force_hyperlink: None, hover: None, ground: heme_terminal::Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] } }, ink, 0);
InkPen { foreground: heme_ui_tokens::PackedColor::from_raw(heme_terminal::pack_color(pen.fg)), attributes: pen.attr.bits }
}

impl Theme {
/// Resolves all semantic surface and ink tokens for `(mode, depth, ground)`.
pub fn from_ground(mode: heme_ui_tokens::Theme, depth: ColorDepth, ground: heme_terminal::Ground) -> Theme {
let faint = theme_ink(mode, depth, heme_ui_tokens::Ink::Faint);
let accent = theme_ink(mode, depth, heme_ui_tokens::Ink::Accent);
Theme { sunken: theme_tone(mode, depth, heme_ui_tokens::Tone::Sunken, ground), base: theme_tone(mode, depth, heme_ui_tokens::Tone::Base, ground), raised: theme_tone(mode, depth, heme_ui_tokens::Tone::Raised, ground), overlay: theme_tone(mode, depth, heme_ui_tokens::Tone::Overlay, ground), selected: theme_tone(mode, depth, heme_ui_tokens::Tone::Selected, ground), text: theme_ink(mode, depth, heme_ui_tokens::Ink::Text), title: theme_ink(mode, depth, heme_ui_tokens::Ink::Title), quiet: theme_ink(mode, depth, heme_ui_tokens::Ink::Quiet), faint, accent, link: theme_ink(mode, depth, heme_ui_tokens::Ink::Link), ok: theme_ink(mode, depth, heme_ui_tokens::Ink::Ok), warn: theme_ink(mode, depth, heme_ui_tokens::Ink::Warn), danger: theme_ink(mode, depth, heme_ui_tokens::Ink::Danger), border: faint.foreground, border_focus: accent.foreground, depth, mode }
}
}

impl Theme {
/// Resolves all semantic surface and ink tokens for `(mode, depth)`.
pub fn from(mode: heme_ui_tokens::Theme, depth: ColorDepth) -> Theme {
Theme::from_ground(mode, depth, heme_terminal::Ground { follow: false, rgb: None, tones: [0u32; 5], c256: [0u8; 5] })
}
}

impl Theme {
/// Resolves the default dark theme for `depth`.
pub fn dark(depth: ColorDepth) -> Theme {
Theme::from(heme_ui_tokens::Theme::Dark, depth)
}
}

impl Theme {
/// Resolves the default light theme for `depth`.
pub fn light(depth: ColorDepth) -> Theme {
Theme::from(heme_ui_tokens::Theme::Light, depth)
}
}

impl Theme {
/// Resolves a `ui.tokens.Ink` (including `Ink.Code { tok }`) directly from `t`'s stored pens,
/// honoring custom overrides for foreground and attributes.
pub fn ink(&self, ink: heme_ui_tokens::Ink) -> InkPen {
match ink {
heme_ui_tokens::Ink::Title => self.title,
heme_ui_tokens::Ink::Text => self.text,
heme_ui_tokens::Ink::Quiet => self.quiet,
heme_ui_tokens::Ink::Faint => self.faint,
heme_ui_tokens::Ink::Accent => self.accent,
heme_ui_tokens::Ink::Link => self.link,
heme_ui_tokens::Ink::Ok => self.ok,
heme_ui_tokens::Ink::Warn => self.warn,
heme_ui_tokens::Ink::Danger => self.danger,
heme_ui_tokens::Ink::Code(tok) => {
let base = self.ink(tok.ink());
let extra = if matches!(tok, heme_ui_tokens::Tok::Keyword) {
heme_ui_tokens::ATTR_BOLD
} else if matches!(tok, heme_ui_tokens::Tok::Comment) {
heme_ui_tokens::ATTR_ITALIC
} else {
0
};
InkPen { foreground: base.foreground, attributes: base.attributes | extra }
},
}
}
}

impl Theme {
/// Resolves a `ui.tokens.Tone` on `t` (`Inherit` returns `ui.tokens.PackedColor.default()`).
pub fn tone(&self, tone: heme_ui_tokens::Tone) -> heme_ui_tokens::PackedColor {
match tone {
heme_ui_tokens::Tone::Inherit => heme_ui_tokens::PackedColor::default(),
heme_ui_tokens::Tone::Sunken => self.sunken,
heme_ui_tokens::Tone::Base => self.base,
heme_ui_tokens::Tone::Raised => self.raised,
heme_ui_tokens::Tone::Overlay => self.overlay,
heme_ui_tokens::Tone::Selected => self.selected,
}
}
}
