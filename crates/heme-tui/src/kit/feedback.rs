//! `pkg/tui/kit/feedback.blood`.
use crate::*;

/// Semantic severity for compact inline `toast` notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
Info,
Ok,
Warn,
Danger,
}
rt::shown_piece!(ToastKind);
impl std::fmt::Display for ToastKind {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
ToastKind::Info => f.write_str("ToastKind.Info"),
ToastKind::Ok => f.write_str("ToastKind.Ok"),
ToastKind::Warn => f.write_str("ToastKind.Warn"),
ToastKind::Danger => f.write_str("ToastKind.Danger"),
}
}
}

/// Glyph set for `spinner_glyph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpinnerStyle {
Braille,
Ascii,
}
rt::shown_piece!(SpinnerStyle);
impl std::fmt::Display for SpinnerStyle {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
SpinnerStyle::Braille => f.write_str("SpinnerStyle.Braille"),
SpinnerStyle::Ascii => f.write_str("SpinnerStyle.Ascii"),
}
}
}

pub(crate) const ASCII_SPINNER: [&str; 4] = ["|", "/", "-", "\\"];

pub(crate) const BRAILLE_SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub(crate) fn toast_pen(kind: ToastKind, th: &Theme) -> InkPen {
match kind {
ToastKind::Info => th.link,
ToastKind::Ok => th.ok,
ToastKind::Warn => th.warn,
ToastKind::Danger => th.danger,
}
}

/// Returns the spinner frame glyph for `frame`: 10 Braille or 4 ASCII frames.
pub fn spinner_glyph(frame: u64, style: SpinnerStyle) -> Str {
match style {
SpinnerStyle::Ascii => Str::from(&*ASCII_SPINNER[(frame % 4) as usize]),
SpinnerStyle::Braille => Str::from(&*BRAILLE_SPINNER[(frame % 10) as usize]),
}
}

/// Compact one-row toast notification colored by `ToastKind` on the raised surface.
pub fn toast<Msg>(v: &mut View<Msg>, key: &str, kind: ToastKind, msg: &str) {
let th = v.theme();
let pen = toast_pen(kind, &th);
v.row_keyed(key, Box { width: Sizing::Fill, height: Sizing::fixed(1), background: th.raised, padding: Insets::x(1), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| v.text_untrusted(msg, TextOptions { foreground: pen.foreground, background: th.raised, attributes: pen.attributes, bold: true, width: Sizing::Hug, height: Sizing::Hug, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }));
}
