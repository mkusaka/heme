//! `pkg/tui/kit/dialog.blood`.
use crate::*;

/// Button-label and sizing options for `confirm_dialog`.
#[derive(Clone, Debug)]
pub struct ConfirmOptions {
pub ok_label: Str,
pub cancel_label: Str,
pub width: Sizing,
pub height: Sizing,
}

/// Applies `modal` defaults (`background = th.overlay`, `border = Rounded`,
/// `border_color = th.border_focus`, `padding = Insets.x(1)`) when unset, matching
/// `resolve_card_box`.
pub fn resolve_modal_overlay(overlay: Overlay, th: &Theme) -> Overlay {
let background = if overlay.background.is_default() {
th.overlay
} else {
overlay.background
};
let border: Border = if matches!(overlay.border, Border::None) {
Border::Rounded
} else {
overlay.border
};
let border_color = if overlay.border_color.is_default() {
th.border_focus
} else {
overlay.border_color
};
let padding = if overlay.padding == Insets::zero() {
Insets::x(1)
} else {
overlay.padding
};
Overlay { background, border, border_color, padding, ..overlay }
}

/// Focus-trapping overlay modal with optional bold title and divider.
#[inline]
pub fn modal<E9, Msg>(v: &mut View<Msg>, key: &str, title: &str, options: Overlay, body: impl FnOnce(&mut View<Msg>) -> Result<(), E9>) -> Result<(), E9> {
let th = v.theme();
let o = resolve_modal_overlay(options, &th);
let g = v.open_overlay(key, o);
let end_1__ = {
emit_title(v, title);
body(v)
};
v.end(g);
end_1__
}

/// Returns `(full_width, first_visible_grapheme_width)` for a button label under `wm` (matching
/// layout and painting), clamped to `[1, 1024]` with `first <= full`.
pub(crate) fn dialog_label_widths(s: &str, wm: heme_ui_tokens::WidthMethod) -> (u16, u16) {
let full_u = heme_ui_tokens::str_width_with(s, wm).max(1);
let full = if full_u > 1024 {
1024
} else {
full_u as u16
};
let mut g1_u = 0u64;
let mut i = 0u64;
let n = s.len() as u64;
while i < n && g1_u == 0 {
let ce = rt::text::cluster_bounded(s, i, n).end;
if ce <= i {
break;
}
g1_u = heme_ui_tokens::cluster_width_with(s, i, ce, wm);
i = ce;
}
let g1 = if g1_u < 1 {
1
} else if g1_u > full as u64 {
full
} else {
g1_u as u16
};
(full, g1)
}

/// Confirmation overlay dialog with title, wrapped prompt, and Cancel + primary OK buttons.
pub fn confirm_dialog<Msg>(v: &mut View<Msg>, key: &str, title: &str, prompt: &str, on_ok: Msg, on_cancel: Msg, options: &ConfirmOptions) {
let th = v.theme();
let vw = v.width();
let vh = v.height();
let wm = v.width_method;
let (c_txt, c_g1) = dialog_label_widths(&options.cancel_label, wm);
let (o_txt, o_g1) = dialog_label_widths(&options.ok_label, wm);
let target_w = match options.width {
Sizing::Fixed(cells) => cells,
Sizing::Percent(percent) => {
let p = if percent > 100 {
100
} else {
percent as u64
};
((vw as u64 * p) / 100) as u16
},
Sizing::Hug => {
let mut max_w = heme_ui_tokens::str_width_with(title, wm).max(c_txt as u64 + o_txt as u64 + 6);
let plen = prompt.len() as u64;
let mut pos = 0u64;
loop {
let (le, nl) = line_bounds(prompt, pos, plen);
let lw = heme_ui_tokens::str_width_range_with(prompt, pos, le, wm, 0);
if lw > max_w {
max_w = lw;
}
if nl >= plen {
break;
}
pos = nl + 1;
}
let total = max_w.saturating_add(4);
if total > vw as u64 {
vw
} else {
total as u16
}
},
Sizing::Fill | Sizing::FillWeight(_) => vw,
};
let target_h = match options.height {
Sizing::Fixed(cells) => cells,
Sizing::Percent(percent) => {
let p = if percent > 100 {
100
} else {
percent as u64
};
((vh as u64 * p) / 100) as u16
},
Sizing::Hug | Sizing::Fill | Sizing::FillWeight(_) => vh,
};
let dlg_w = if vw < target_w {
vw
} else {
target_w
};
let dlg_h = if vh < target_h {
vh
} else {
target_h
};
let pad_x = if dlg_w <= 8 || (dlg_w >= 4 && c_g1 + o_g1 > dlg_w - 4) {
0
} else {
1
};
let chrome_x = 2 + u16::try_from(pad_x).unwrap() * 2;
let avail = if dlg_w > chrome_x {
dlg_w - chrome_x
} else {
0
};
// Stack actions vertically when both first graphemes cannot fit side by side and height allows.
let stack_actions = avail >= 1 && dlg_h >= 4 && c_g1 + o_g1 > avail;
let pad_y = if dlg_h <= 5 || (stack_actions && dlg_h <= 6) {
0
} else {
1
};
let gap = if dlg_h <= 6 || (stack_actions && dlg_h <= 8) {
0
} else {
1
};
v.overlay(key, Overlay { width: Sizing::fixed(dlg_w), height: options.height, gap, background: th.overlay, border_color: th.border_focus, border: Border::Rounded, padding: Insets::xy(pad_x, pad_y), backdrop: true, trap_focus: true, min_width: 0, max_width: 65535, min_height: 0, max_height: 65535, offset_x: 0, offset_y: 0, align: Align::Stretch, justify: Justify::Start, anchor: Anchor::Center, backdrop_alpha: 0, focusable: false, selected: false }, |v| {
if (!stack_actions && dlg_h >= 4) || (stack_actions && dlg_h >= 5) {
emit_title(v, title);
}
// Wrap the prompt in a clipped zero-minimum box and reserve the action row(s) so
// vertical overflow trims the prompt rather than hiding the buttons behind a focus trap.
v.box_keyed("prompt", Box { width: Sizing::Fill, height: Sizing::Hug, min_height: 0, clip: true, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, min_width: 0, max_width: 65535, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, focusable: false, selected: false }, |v| v.text(prompt, TextOptions { width: Sizing::Fill, wrap: true, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), height: Sizing::Hug, attributes: 0, cut: heme_ui_tokens::Cut::Right, align: heme_ui_tokens::TextAlign::Start, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false }));
let tight: Insets = Insets::zero();
if stack_actions {
let cancel_text: &str = if avail >= c_g1 {
&options.cancel_label
} else {
"N"
};
let ok_text: &str = if avail >= o_g1 {
&options.ok_label
} else {
"Y"
};
v.col_keyed("actions", Box { width: Sizing::Fill, min_height: 2, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, max_height: 65535, gap: 0, align: Align::Stretch, justify: Justify::Start, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("cancel", cancel_text, on_cancel, ButtonOptions { width: Sizing::Fill, padding: tight, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false });
v.button("ok", ok_text, on_ok, ButtonOptions { width: Sizing::Fill, padding: tight, emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false });
});
} else {
// Shed gap (2 -> 1 -> 0) and button padding (1 -> 0) before truncating either label; when
// truncation is unavoidable, protect each button's first visible grapheme (or substitute
// distinct 1-cell fallback labels when a wide first grapheme cannot fit).
let (act_gap, cancel_opts, ok_opts, fb_cancel, fb_ok) = if c_txt + o_txt + 6 <= avail {
(2, ButtonOptions { foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, width: Sizing::Hug, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, false, false)
} else if c_txt + o_txt + 5 <= avail {
(1, ButtonOptions { width: Sizing::fixed(c_txt + 2), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::fixed(o_txt + 2), emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, false, false)
} else if c_txt + o_txt + 4 <= avail {
(0, ButtonOptions { width: Sizing::fixed(c_txt + 2), foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::fixed(o_txt + 2), emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { right: 1, left: 1, top: 0, bottom: 0 }, attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, false, false)
} else if c_txt + o_txt + 1 <= avail {
(1, ButtonOptions { width: Sizing::fixed(c_txt), padding: tight, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::fixed(o_txt), padding: tight, emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, false, false)
} else if c_txt + o_txt <= avail {
(0, ButtonOptions { width: Sizing::fixed(c_txt), padding: tight, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::fixed(o_txt), padding: tight, emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, false, false)
} else if avail < 2 {
(0, ButtonOptions { width: Sizing::Fill, padding: tight, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::Fill, padding: tight, emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, avail < c_g1, avail < o_g1)
} else {
let bgap = if avail >= c_g1 + o_g1 + 1 {
1
} else {
0
};
let budget = avail - bgap;
let (min_c, min_o): (u16, u16) = if c_g1 + o_g1 <= budget {
(c_g1, o_g1)
} else {
(1, 1)
};
let mut cw = min_c;
let mut ow = min_o;
let mut rem = budget - cw - ow;
let add_c = (c_txt - cw).min(rem / 2);
cw += add_c;
rem -= add_c;
let add_o = (o_txt - ow).min(rem);
ow += add_o;
rem -= add_o;
if rem > 0 && cw < c_txt {
cw += (c_txt - cw).min(rem);
}
(u8::try_from(bgap).unwrap(), ButtonOptions { width: Sizing::fixed(cw), padding: tight, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, emphasis: Emphasis::Secondary, disabled: false }, ButtonOptions { width: Sizing::fixed(ow), padding: tight, emphasis: Emphasis::Primary, foreground: heme_ui_tokens::PackedColor::default(), background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), attributes: 0, border: Border::None, bold: false, dim: false, italic: false, underline: false, reverse: false, strike: false, disabled: false }, cw < c_g1, ow < o_g1)
};
let cancel_text: &str = if fb_cancel {
"N"
} else {
&options.cancel_label
};
let ok_text: &str = if fb_ok {
"Y"
} else {
&options.ok_label
};
v.row_keyed("actions", Box { width: Sizing::Fill, min_height: 1, gap: act_gap, justify: Justify::End, background: heme_ui_tokens::PackedColor::default(), hover_background: heme_ui_tokens::PackedColor::default(), border_color: heme_ui_tokens::PackedColor::default(), padding: Insets { top: 0, right: 0, bottom: 0, left: 0 }, height: Sizing::Hug, min_width: 0, max_width: 65535, max_height: 65535, align: Align::Stretch, border: Border::None, clip: false, focusable: false, selected: false }, |v| {
v.button("cancel", cancel_text, on_cancel, cancel_opts);
v.button("ok", ok_text, on_ok, ok_opts);
});
}
});
}
