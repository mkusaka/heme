//! `apps/bbat/render/chrome.blood`.
use crate::*;

pub(crate) fn render_spaces(out: &mut Bytes, count: u64) {
if count > 0 {
let n: u64 = out.len() as u64;
out.resize((n + count) as usize, b' ');
}
}

pub fn render_glyphs(out: &mut Bytes, glyph: &[u8], count: u64) {
let mut i: u64 = 0;
while i < count {
rt::push_bytes(out, glyph);
i += 1;
}
}

/// Every row shares the same number field, including rows before the first five-digit number.
pub(crate) fn render_line_no(out: &mut Bytes, line_no: u64, width: u64) {
let digits = rt::text::decimal_len(line_no);
if digits < width {
render_spaces(out, width - digits);
}
rt::bytes::bytes_::push_u64(out, line_no);
rt::push_byte(out, b' ');
}

/// The `"│ "` grid border, painted with the gutter color when colors are on.
pub(crate) fn render_grid_bar(out: &mut Bytes, opts: RenderOpts) {
if opts.color_enabled {
push_sgr_color(out, opts.palette.gutter, opts.color_depth);
}
rt::push_bytes(out, &GLYPH_V);
if opts.color_enabled {
push_sgr_reset(out);
}
rt::push_byte(out, b' ');
}

/// The git diff marker (`+`, `~`, `_`, `‾` or a space) and its trailing space.
pub(crate) fn render_change_marker(out: &mut Bytes, opts: RenderOpts, changes: &[ChangeKind], line_no: u64) {
let kind: ChangeKind = render_change_at(line_no, changes);
if opts.color_enabled {
let mut c: ThemeColor = opts.palette.gutter;
if matches!(kind, ChangeKind::Added) {
c = opts.palette.git_add;
}
if matches!(kind, ChangeKind::Modified) {
c = opts.palette.git_mod;
}
if matches!(kind, ChangeKind::RemovedBelow) {
c = opts.palette.git_del;
}
if matches!(kind, ChangeKind::RemovedAbove) {
c = opts.palette.git_del;
}
push_sgr_color(out, c, opts.color_depth);
}
if matches!(kind, ChangeKind::Added) {
rt::push_byte(out, b'+');
} else if matches!(kind, ChangeKind::Modified) {
rt::push_byte(out, b'~');
} else if matches!(kind, ChangeKind::RemovedBelow) {
rt::push_byte(out, b'_');
} else if matches!(kind, ChangeKind::RemovedAbove) {
rt::push_bytes(out, &GLYPH_OVERLINE);
} else {
rt::push_byte(out, b' ');
}
rt::push_byte(out, b' ');
if opts.color_enabled {
push_sgr_reset(out);
}
}

/// The content-line panel: number, marker, grid border.
pub(crate) fn render_panel_prefix(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom, line_no: u64, changes: &[ChangeKind]) {
if geom.width == 0 {
return;
}
if opts.color_enabled {
push_sgr_color(out, opts.palette.line_number, opts.color_depth);
}
if geom.number_width > 0 {
render_line_no(out, line_no, geom.number_width);
}
if geom.changes {
render_change_marker(out, opts, changes, line_no);
}
if opts.color_enabled {
push_sgr_reset(out);
}
if geom.grid {
render_grid_bar(out, opts);
}
}

/// The blank panel of a wrapped continuation row: spaces where the number and marker would be.
pub(crate) fn render_continuation(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom) {
if geom.width == 0 {
return;
}
render_spaces(out, geom.width);
if geom.grid {
render_grid_bar(out, opts);
}
}

/// A full-width horizontal rule: `─` × `width`, a joint glyph at the panel edge, then the rest.
pub(crate) fn render_rule(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom, mid: &[u8]) {
let w: u64 = opts.term_width;
if opts.color_enabled {
push_sgr_color(out, opts.palette.gutter, opts.color_depth);
}
if geom.width > 0 {
render_glyphs(out, &GLYPH_H, geom.width);
rt::push_bytes(out, mid);
let rest: u64 = if w > geom.width + 1 {
w - geom.width - 1
} else {
0
};
render_glyphs(out, &GLYPH_H, rest);
} else {
render_glyphs(out, &GLYPH_H, w);
}
if opts.color_enabled {
push_sgr_reset(out);
}
rt::push_byte(out, b'\n');
}

/// The `style.rule` separator drawn between files: a plain terminal-width rule.
pub(crate) fn render_term_rule(out: &mut Bytes, opts: RenderOpts) {
if opts.color_enabled {
push_sgr_color(out, opts.palette.gutter, opts.color_depth);
}
render_glyphs(out, &GLYPH_H, opts.term_width);
if opts.color_enabled {
push_sgr_reset(out);
}
rt::push_byte(out, b'\n');
}

/// Space up to and including the panel, then the grid border when the panel is visible.
pub(crate) fn render_header_prefix(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom) {
if geom.width == 0 {
return;
}
render_spaces(out, geom.width);
if geom.grid {
render_grid_bar(out, opts);
}
}

/// `File: <name>` with the name in bold, plus `tag` (`   <BINARY>`, `   <EMPTY>`, …).
pub(crate) fn render_header_filename(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom, name: &str, tag: &str) {
render_header_prefix(out, opts, geom);
if opts.color_enabled {
push_sgr_color(out, opts.palette.header_label, opts.color_depth);
rt::push_bytes(out, b"File: ");
let hv: ThemeColor = opts.palette.header_value;
let bold: ThemeColor = ThemeColor { r: hv.r, g: hv.g, b: hv.b, ansi256: hv.ansi256, flags: hv.flags | COLOR_BOLD };
push_sgr_color(out, bold, opts.color_depth);
rt::push_bytes(out, name.as_bytes());
if !tag.is_empty() {
push_sgr_color(out, opts.palette.header_label, opts.color_depth);
rt::push_bytes(out, tag.as_bytes());
}
push_sgr_reset(out);
} else {
rt::push_bytes(out, b"File: ");
rt::push_bytes(out, name.as_bytes());
rt::push_bytes(out, tag.as_bytes());
}
rt::push_byte(out, b'\n');
}

/// `Size: 12.3 KB` with the value in bold (matching `bat 0.27.0` and `render_header_filename`).
pub(crate) fn render_header_size(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom, sz: u64) {
render_header_prefix(out, opts, geom);
if opts.color_enabled {
push_sgr_color(out, opts.palette.header_label, opts.color_depth);
rt::push_bytes(out, b"Size: ");
let hv: ThemeColor = opts.palette.header_value;
let bold: ThemeColor = ThemeColor { r: hv.r, g: hv.g, b: hv.b, ansi256: hv.ansi256, flags: hv.flags | COLOR_BOLD };
push_sgr_token(out, bold, opts.color_depth);
format_file_size(sz, out);
push_sgr_reset(out);
} else {
rt::push_bytes(out, b"Size: ");
format_file_size(sz, out);
}
rt::push_byte(out, b'\n');
}

/// The "binary content will not be printed" warning `bat` emits when a binary file is shown without
/// a header (`-p` with decorations or forced color).
pub(crate) fn render_binary_warning(out: &mut Bytes, name: &str, color_enabled: bool) {
if color_enabled {
rt::push_bytes(out, b"\x1b[33m");
}
rt::push_bytes(out, b"[hbat warning]");
if color_enabled {
push_sgr_reset(out);
}
rt::push_bytes(out, b": Binary content from file '");
rt::push_bytes(out, name.as_bytes());
rt::push_bytes(out, b"' will not be printed to the terminal (but will be present if the output of 'hbat' is piped). You can use 'hbat -A' to show the binary file contents.\n");
}

/// The `8<` separator between two printed ranges: bat's fake panel of ` ...` plus the grid border,
/// then `─ ` and ` ─` runs sized to `term_width`, painted with the gutter color.
pub(crate) fn render_snip(out: &mut Bytes, opts: RenderOpts, geom: PanelGeom) {
let panel_cols: u64 = if geom.width == 0 {
0
} else if geom.grid {
geom.width + 2
} else {
geom.width - 1
};
let w: u64 = opts.term_width;
let rem: u64 = if w > panel_cols + 2 {
w - panel_cols - 2
} else {
0
};
let l_reps: u64 = (rem + 1) / 4;
let r_reps: u64 = if rem > l_reps * 2 {
(rem - l_reps * 2) / 2
} else {
0
};
if opts.color_enabled {
push_sgr_color(out, opts.palette.gutter, opts.color_depth);
}
if geom.width > 0 {
let pad_chars = if geom.grid {
geom.width
} else {
geom.width - 1
};
let mut k: u64 = 0;
while k < pad_chars {
if k == 0 {
rt::push_byte(out, b' ');
} else if k < 4 {
rt::push_byte(out, b'.');
} else {
rt::push_byte(out, b' ');
}
k += 1;
}
if geom.grid {
rt::push_bytes(out, &GLYPH_V);
rt::push_byte(out, b' ');
}
}
let mut l: u64 = 0;
while l < l_reps {
rt::push_bytes(out, &GLYPH_H);
rt::push_byte(out, b' ');
l += 1;
}
rt::push_bytes(out, b"8<");
let mut r: u64 = 0;
while r < r_reps {
rt::push_byte(out, b' ');
rt::push_bytes(out, &GLYPH_H);
r += 1;
}
if opts.color_enabled {
push_sgr_reset(out);
}
rt::push_byte(out, b'\n');
}

/// Decode one UTF-8 scalar starting at `line[at]` (caller guarantees `at < line.len()` and
/// `line[at] >= 0x80`). Returns `(scalar, byte_len)` for a valid 2-, 3- or 4-byte sequence, or
/// `(0xFFFD, 1)` on any stray continuation, overlong, surrogate or truncated byte so callers
/// always advance by at least one byte and never split a valid scalar.
#[inline]
pub(crate) fn render_decode_utf8(line: &[u8], at: u64) -> (u32, u64) {
let dec: Decoded = match rt::bytes::decode_utf8_at(line, at) { Ok(v) => v, Err(_) => return (0xFFFD, 1) };
let cp: u32 = dec.c;
(cp, dec.len)
}

/// Display width of one escaped invalid UTF-8 byte (`\xXX`) under `-A`.
pub(crate) const SHOW_ALL_BYTE_WIDTH: u64 = 4;

/// Display width of one escaped C1 control (`\u{xx}`) under `-A`.
pub(crate) const SHOW_ALL_C1_WIDTH: u64 = 6;

/// How `-A` renders one non-ASCII unit decoded by `render_decode_utf8`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ShowAllNonAscii {
InvalidByte,
C1,
Scalar,
}

/// Classify a decoded non-ASCII `(cp, len)` pair (caller ensures the lead byte is `>= 0x80`).
/// Every valid non-ASCII UTF-8 scalar has `len >= 2`, so `len == 1` distinguishes an invalid byte
/// from a valid 3-byte `U+FFFD`.
#[inline(always)]
pub(crate) fn render_classify_non_ascii(cp: u32, len: u64) -> ShowAllNonAscii {
if len == 1 {
return ShowAllNonAscii::InvalidByte;
}
if cp >= 0x80 && cp <= 0x9F {
return ShowAllNonAscii::C1;
}
ShowAllNonAscii::Scalar
}

/// Consume one display unit for both measurement and wrapping. Retained terminal
/// escapes have zero width and cannot be split, except in explicit show-all mode.
#[inline(always)]
pub(crate) fn render_cell(line: &[u8], i: u64, col: u64, tabw: u64, show_all: bool, caret: bool) -> (u64, u64) {
let b = line[i as usize];
if b >= 0x20 && b < 0x7F {
return (i + 1, 1);
}
if b == b'\t' {
return (i + 1, tabw - col % tabw);
}
if !show_all {
let end = heme_ansi::sequence_end(line, i);
if end > i {
return (end, 0);
}
}
if b < 0x80 {
return (i + 1, if show_all && caret {
2
} else {
1
});
}
let (cp, len) = render_decode_utf8(line, i);
if show_all {
let w = match render_classify_non_ascii(cp, len) {
ShowAllNonAscii::InvalidByte => SHOW_ALL_BYTE_WIDTH,
ShowAllNonAscii::C1 => SHOW_ALL_C1_WIDTH,
ShowAllNonAscii::Scalar => rt::text::char_width(rt::text::Char(cp)),
};
return (i + len, w);
}
(i + len, rt::text::char_width(rt::text::Char(cp)))
}

/// The tab stop the renderer measures against. An explicit `--tabs=N` expands to N, `-A` spells
/// a tab out with the 4-column default, and a tab left raw for the terminal lands on the 8-column
/// stops every terminal uses.
pub(crate) fn render_tab_width(opts: RenderOpts) -> u64 {
if opts.tabs != 0 {
return opts.tabs;
}
if opts.show_all {
4
} else {
8
}
}

/// The columns a row's panel occupies before its content starts. Raw tab bytes are left for the
/// terminal, so their stops count from the start of the whole printed row, panel included.
pub(crate) fn render_row_start(opts: RenderOpts, geom: PanelGeom) -> u64 {
if opts.tabs != 0 || opts.show_all {
return 0;
}
if geom.grid && geom.width > 0 {
geom.width + 2
} else {
geom.width
}
}

/// Display columns of `line`, where `base` is the column the segment starts at: a raw tab reaches
/// the next tab stop of the row, not of the segment.
pub(crate) fn render_width(line: &[u8], tabw: u64, show_all: bool, caret: bool, base: u64) -> u64 {
let mut i: u64 = 0;
let mut cols: u64 = 0;
while i < line.len() as u64 {
let (next, adv) = render_cell(line, i, base + cols, tabw, show_all, caret);
cols += adv;
i = next;
}
cols
}

/// `bat 0.27.0` wraps `character` wherever the row belongs to the renderer: on a terminal, or as
/// soon as color or a decoration paints it. A plain, uncolored pipe passes through untouched
/// under `--wrap=character`. `never` never wraps, and `auto` wraps only when decorations are on
/// and the row is a terminal's (or carries a grid): a pipe gets one physical line per input line
/// whatever `--terminal-width` says.
///
/// The rule is stated here once: passthrough, the color-only fast path and every painted row ask
/// this one predicate, so no caller keeps its own copy of it.
pub(crate) fn render_wrap_enabled(opts: RenderOpts) -> bool {
match opts.wrap {
WrapMode::Never => false,
WrapMode::Character => opts.color_enabled || opts.deco_enabled || opts.is_tty,
WrapMode::Auto => opts.deco_enabled && (opts.is_tty || opts.style.grid),
}
}

/// `true` when a style carries any component at all. `plain` is the only style whose rows keep the
/// input's own line endings; every other style terminates its last row (`bat 0.26.1`).
pub(crate) fn render_style_decorates(s: StyleFlags) -> bool {
style_has_any_deco(s) || s.snip
}

/// Fast ASCII-printable wrap scan: skips 32 bytes/iter when `!show_all`, falling back to
/// `render_wrap_end` if any byte in the segment or the boundary byte (which may be a zero-width
/// combining mark or retained ANSI escape) falls outside `0x20..=0x7E`.
#[inline(always)]
pub(crate) fn render_wrap_end_fast(line: &[u8], from: u64, content: u64, tabw: u64, show_all: bool, caret: bool, base: u64) -> u64 {
let n: u64 = line.len() as u64;
if !show_all && content > 0 && from < n {
let rem: u64 = n.wrapping_sub(from);
let take: u64 = if rem < content {
rem
} else {
content
};
let stop: u64 = from.wrapping_add(take);
if is_ascii_printable(&line[from as usize..stop as usize], take) && (stop == n || line[stop as usize].wrapping_sub(0x20) < 0x5F) {
return stop;
}
}
render_wrap_end(line, from, content, tabw, show_all, caret, base)
}

/// The end offset of the wrap segment starting at `from`: never splits a valid UTF-8 scalar
/// (including under `-A`), counts terminal display cells from the row column `base`, keeps
/// zero-width scalars attached to their base character, and always advances at least one
/// scalar/byte.
pub(crate) fn render_wrap_end(line: &[u8], from: u64, content: u64, tabw: u64, show_all: bool, caret: bool, base: u64) -> u64 {
let n: u64 = line.len() as u64;
let mut i: u64 = from;
let mut cols: u64 = 0;
while i < n {
let (next, adv) = render_cell(line, i, base + cols, tabw, show_all, caret);
if adv > 0 && cols + adv > content && cols > 0 {
break;
}
cols += adv;
i = next;
}
if i == from {
if from < n {
from + 1
} else {
n
}
} else {
i
}
}

/// Copy `src[from..to]` into `out` with tabs expanded to `opts.tabs` stops, or with show-all
/// notation substituted when `-A` is active. Files without tabs take one `push_bytes`.
pub(crate) fn render_push_content(out: &mut Bytes, src: &[u8], from: u64, to: u64, opts: RenderOpts, col: &mut u64, has_tab: bool) {
if !opts.show_all {
if opts.tabs == 0 || !has_tab {
rt::push_bytes(out, &src[from as usize..to as usize]);
return;
}
let tabw = opts.tabs;
let mut i = from;
let mut run = from;
while i < to {
let (next, adv) = render_cell(src, i, *col, tabw, false, false);
if src[i as usize] == b'\t' {
rt::push_bytes(out, &src[run as usize..i as usize]);
render_spaces(out, adv);
run = next;
}
*col += adv;
i = next;
}
rt::push_bytes(out, &src[run as usize..to as usize]);
return;
}
render_push_show_all(out, src, from, to, opts, col);
}

/// `-A` notation: spaces become `·`, tabs become `↹` or a `├──┤` run, CR/LF/DEL and controls become
/// their U+24xx pictures (caret mode uses `^X` instead), C1 controls become `\u{xx}`, and invalid
/// UTF-8 bytes become `\xXX` (matching `bat` in both notations).
pub(crate) fn render_push_show_all(out: &mut Bytes, src: &[u8], from: u64, to: u64, opts: RenderOpts, col: &mut u64) {
let tabw: u64 = render_tab_width(opts);
let caret: bool = matches!(opts.show_all_notation, ShowAllNotation::Caret);
let ctrl_w: u64 = if caret {
2
} else {
1
};
let mut i: u64 = from;
while i < to {
let b: u8 = src[i as usize];
if b == b'\t' {
let adv: u64 = tabw - (*col % tabw);
if adv <= 1 {
rt::push_bytes(out, &GLYPH_TAB);
} else {
rt::push_bytes(out, &GLYPH_BRANCH_L);
let mut k: u64 = 2;
while k < adv {
rt::push_bytes(out, &GLYPH_H);
k += 1;
}
rt::push_bytes(out, &GLYPH_BRANCH_R);
}
*col += adv;
i += 1;
} else if b == b'\r' {
if caret {
rt::push_byte(out, b'^');
rt::push_byte(out, b'M');
} else {
rt::push_bytes(out, &GLYPH_CR);
}
*col += ctrl_w;
i += 1;
} else if b == b'\n' {
if caret {
rt::push_byte(out, b'^');
rt::push_byte(out, b'J');
} else {
rt::push_bytes(out, &GLYPH_LF);
}
*col += ctrl_w;
i += 1;
} else if b < 0x20 {
if caret {
rt::push_byte(out, b'^');
rt::push_byte(out, b + 64);
} else {
rt::push_bytes(out, b"\xe2\x90");
rt::push_byte(out, 0x80 + b);
}
*col += ctrl_w;
i += 1;
} else if b == 0x7F {
if caret {
rt::push_byte(out, b'^');
rt::push_byte(out, b'?');
} else {
rt::push_bytes(out, &GLYPH_DEL);
}
*col += ctrl_w;
i += 1;
} else if b == b' ' {
rt::push_bytes(out, &GLYPH_MIDDOT);
*col += 1;
i += 1;
} else if b < 0x80 {
rt::push_byte(out, b);
*col += 1;
i += 1;
} else {
let (cp, len) = render_decode_utf8(&src[..to as usize], i);
match render_classify_non_ascii(cp, len) {
ShowAllNonAscii::InvalidByte => {
rt::push_bytes(out, b"\\x");
rt::bytes::bytes_::push_hex(out, b as u64, 2, Case::Upper);
*col += SHOW_ALL_BYTE_WIDTH;
},
ShowAllNonAscii::C1 => {
rt::push_bytes(out, b"\\u{");
rt::bytes::bytes_::push_hex(out, cp as u64, 2, Case::Lower);
rt::push_byte(out, b'}');
*col += SHOW_ALL_C1_WIDTH;
},
ShowAllNonAscii::Scalar => {
rt::push_bytes(out, &src[i as usize..(i + len) as usize]);
*col += rt::text::char_width(rt::text::Char(cp));
},
}
i += len;
}
}
}
