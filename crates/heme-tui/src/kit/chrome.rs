//! `pkg/tui/kit/chrome.blood`.
use crate::*;

/// One keybinding hint rendered by `key_hints`.
#[derive(Clone, Debug)]
pub struct KeyHint {
pub key: Str,
pub label: Str,
}

/// One display-only tab entry rendered by `tabs`.
#[derive(Clone, Debug)]
pub struct TabItem {
pub label: Str,
}

/// Emits a bold title and horizontal divider when `title` is non-empty.
pub fn emit_title<Msg>(v: &mut View<Msg>, title: &str) {
if !title.is_empty() {
let th = v.theme();
v.text(title, TextOptions { foreground: th.title.foreground, attributes: th.title.attributes, bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.divider(DividerOptions { foreground: th.border, border: Border::Single, background: heme_ui_tokens::PackedColor::default(), attributes: 0, axis: Axis::Horizontal });
}
}

/// Applies `panel` defaults (`background = th.base`, `border_color = th.border`,
/// `padding = Insets.x(1)`) when unset, matching `resolve_card_box`.
pub fn resolve_panel_box(layout: Box, th: &Theme) -> Box {
let background = if layout.background.is_default() {
th.base
} else {
layout.background
};
let border_color = if layout.border_color.is_default() {
th.border
} else {
layout.border_color
};
let padding = if layout.padding == Insets::zero() {
Insets::x(1)
} else {
layout.padding
};
Box { background, border_color, padding, ..layout }
}

/// Applies `card` defaults (`background = th.raised`, `border = Rounded`,
/// `border_color = th.border`, `padding = Insets.x(1)`) when unset.
pub fn resolve_card_box(layout: Box, th: &Theme) -> Box {
let background = if layout.background.is_default() {
th.raised
} else {
layout.background
};
let border: Border = if matches!(layout.border, Border::None) {
Border::Rounded
} else {
layout.border
};
let border_color = if layout.border_color.is_default() {
th.border
} else {
layout.border_color
};
let padding = if layout.padding == Insets::zero() {
Insets::x(1)
} else {
layout.padding
};
Box { background, border, border_color, padding, ..layout }
}

/// Bordered content panel with optional bold title and divider.
#[inline]
pub fn panel<E9, Msg>(v: &mut View<Msg>, key: &str, title: &str, layout: Box, body: impl FnOnce(&mut View<Msg>) -> Result<(), E9>) -> Result<(), E9> {
let th = v.theme();
let b = resolve_panel_box(layout, &th);
let g = v.open_col_keyed(key, b);
let end_1__ = {
emit_title(v, title);
body(v)
};
v.end(g);
end_1__
}

/// Rounded raised card container.
#[inline]
pub fn card<E9, Msg>(v: &mut View<Msg>, key: &str, layout: Box, body: impl FnOnce(&mut View<Msg>) -> Result<(), E9>) -> Result<(), E9> {
let th = v.theme();
let b = resolve_card_box(layout, &th);
let g = v.open_col_keyed(key, b);
let end_2__ = {
body(v)
};
v.end(g);
end_2__
}

/// Single-row status bar with bold left text and quiet right text.
pub fn status_bar<Msg>(v: &mut View<Msg>, key: &str, left: &str, right: &str) {
let th = v.theme();
v.row_keyed(key, Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 1, background: th.raised, padding: Insets::x(1), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.text(left, TextOptions { foreground: th.text.foreground, attributes: th.text.attributes, bold: true, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
v.spacer(Sizing::Fill, Sizing::fixed(1));
v.text(right, TextOptions { foreground: th.quiet.foreground, attributes: th.quiet.attributes, background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false });
});
}

/// Single-row keybinding hints: bold accent key plus quiet label per hint.
pub fn key_hints<Msg>(v: &mut View<Msg>, key: &str, hints: &Vec<KeyHint>) {
let th = v.theme();
let key_st: Style = Style { foreground: th.accent.foreground, attributes: th.accent.attributes, bold: true, background: heme_ui_tokens::PackedColor::default(), dim: false, italic: false, underline: false, reverse: false, strike: false };
let sep_st: Style = Style { foreground: th.quiet.foreground, background: heme_ui_tokens::PackedColor::default(), attributes: 0, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false };
let lbl_st: Style = Style { foreground: th.quiet.foreground, attributes: th.quiet.attributes, background: heme_ui_tokens::PackedColor::default(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false };
v.row_keyed(key, Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 2, padding: Insets::x(1), background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let n = hints.len() as u64;
for i in 0..n {
v.rich(TextOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), width: Sizing::Hug, height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, wrap: false }, |v| {
v.span(&hints[i as usize].key, key_st);
v.span(" ", sep_st);
v.span(&hints[i as usize].label, lbl_st);
});
}
});
}

/// Single-row tab strip with the active tab highlighted.
pub fn tabs<Msg>(v: &mut View<Msg>, key: &str, items: &Vec<TabItem>, active: u64) {
let th = v.theme();
let active_st: Style = Style { foreground: th.accent.foreground, background: th.selected, attributes: th.accent.attributes, bold: true, underline: true, dim: false, italic: false, reverse: false, strike: false };
let idle_st: Style = Style { foreground: th.quiet.foreground, attributes: th.quiet.attributes, background: heme_ui_tokens::PackedColor::default(), bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false };
v.row_keyed(key, Box { width: Sizing::Fill, height: Sizing::fixed(1), gap: 1, background: th.sunken, padding: Insets::x(1), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
let n = items.len() as u64;
for i in 0..n {
if i == active {
v.badge(&items[i as usize].label, active_st);
} else {
v.badge(&items[i as usize].label, idle_st);
}
}
});
}
