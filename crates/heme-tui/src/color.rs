//! `pkg/tui/color.blood`.
use crate::*;

/// Converts `(foreground, background, attributes)` into a `terminal.Style`
/// (`attributes` holds `ui.tokens.ATTR_*` bits).
#[inline]
pub fn to_term_style(foreground: heme_ui_tokens::PackedColor, background: heme_ui_tokens::PackedColor, attributes: u16) -> heme_terminal::Style {
heme_terminal::Style { fg: heme_terminal::unpack_color(foreground.raw()), bg: heme_terminal::unpack_color(background.raw()), attr: heme_terminal::Attr { bits: attributes } }
}
