//! `pkg/ui_tokens/text.blood`.
use crate::*;

/// How terminal grapheme clusters map to cell columns (matches DEC mode 2027 and OpenTUI).
/// - `Wcwidth`: sum each code point's standalone width (legacy terminals, tmux < 3.6, screen, Zellij).
/// - `Unicode`: grapheme-cluster width with VS16, emoji modifiers/ZWJ, flags, spacing marks, and
///   Devanagari/Vedic conjunct widening (kitty, foot, WezTerm, iTerm2, tmux >= 3.6).
/// - `NoZwj`: grapheme-cluster width without collapsing across ZWJ (U+200D).
/// - `UnicodeWide`: widens a multi-scalar cluster carrying a nonzero-width follower to at least 2
///   cells (Ghostty >= 1.3, libghostty), except Fitzpatrick skin-tone modifiers (`U+1F3FB..=U+1F3FF`)
///   and Devanagari RA (`U+0930`) after a virama/linker (which leave a width-1 base at 1), plus
///   Hangul jungseong filler (`U+1160`) after a leading jamo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthMethod {
Wcwidth,
Unicode,
NoZwj,
UnicodeWide,
}
rt::shown_piece!(WidthMethod);
impl std::fmt::Display for WidthMethod {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
WidthMethod::Wcwidth => f.write_str("WidthMethod.Wcwidth"),
WidthMethod::Unicode => f.write_str("WidthMethod.Unicode"),
WidthMethod::NoZwj => f.write_str("WidthMethod.NoZwj"),
WidthMethod::UnicodeWide => f.write_str("WidthMethod.UnicodeWide"),
}
}
}

/// Devanagari `InCB=Consonant` scalars matching `std/unicode.blood` (Unicode 18.0.0):
/// `U+0915..=U+0939`, `U+0958..=U+095F`, `U+0978..=U+097F`, and Extended-A `U+11B0A`.
pub(crate) fn is_devanagari_base(c: u32) -> bool {
(c >= 0x0915 && c <= 0x0939) || (c >= 0x0958 && c <= 0x095F) || (c >= 0x0978 && c <= 0x097F) || c == 0x11B0A
}

pub(crate) fn is_devanagari_virama(c: u32) -> bool {
c == 0x094D || c == 0x1CF5 || c == 0x1CF6
}

/// Unicode 18.0.0 `InCB=Linker` scalars (classes 6 and 18 in `std/unicode.blood`).
pub(crate) fn is_conjunct_linker(c: u32) -> bool {
if c < 0x094D || c > 0x11F42 {
return false;
}
c == 0x094D || c == 0x09CD || c == 0x0ACD || c == 0x0B4D || c == 0x0C4D || c == 0x0D4D || c == 0x1039 || c == 0x17D2 || c == 0x1A60 || c == 0x1B44 || c == 0x1BAB || c == 0x1CF5 || c == 0x1CF6 || c == 0xA9C0 || c == 0xAAF6 || c == 0x10A3F || c == 0x11133 || c == 0x113D0 || c == 0x1193E || c == 0x11A3A || c == 0x11A47 || c == 0x11A99 || c == 0x11F42
}

pub(crate) fn is_fitzpatrick(c: u32) -> bool {
c >= 0x1F3FB && c <= 0x1F3FF
}

/// Whether `codepoint` is a control, line/paragraph separator, bidirectional formatter, or
/// invisible format scalar that should be filtered from untrusted single-line labels and URL
/// previews.
///
/// Returns `true` for `ZWNJ`/`ZWJ` (`U+200C`/`U+200D`) and `LS`/`PS` (`U+2028`/`U+2029`), so do
/// not use it for general prose or emoji rendering. Does not reject UTF-16 surrogates
/// (`0xD800..=0xDFFF`) or values above `0x10_FFFF`; callers validating raw integers must check
/// scalar-value bounds separately.
#[inline]
pub fn is_hidden_or_control(codepoint: u32) -> bool {
codepoint <= 0x1F || codepoint == 0x7F || (codepoint >= 0x80 && codepoint <= 0x9F) || codepoint == 0x00AD || codepoint == 0x061C || codepoint == 0x180E || (codepoint >= 0x200B && codepoint <= 0x200F) || codepoint == 0x2028 || codepoint == 0x2029 || (codepoint >= 0x202A && codepoint <= 0x202E) || (codepoint >= 0x2060 && codepoint <= 0x2064) || bidi_is_isolate_formatter(codepoint) || (codepoint >= 0x206A && codepoint <= 0x206F) || codepoint == 0xFEFF || (codepoint >= 0xFFF9 && codepoint <= 0xFFFB) || (codepoint >= 0xE0000 && codepoint <= 0xE007F)
}

/// Standalone code-point width for terminal layout, preserving Hangul conjoining jamo fillers
/// (`U+115F` and `U+1160`) as width 2/1 and lone regional indicators (`U+1F1E6..=U+1F1FF`)
/// as width 1 per OpenTUI's width map.
pub fn scalar_width(c: u32) -> u64 {
if c >= 32 && c < 127 {
return 1;
}
if c == 0x1160 || (c >= 0x1F1E6 && c <= 0x1F1FF) {
return 1;
}
rt::text::char_width(rt::text::Char(c))
}

pub(crate) fn is_hangul_lead(c: u32) -> bool {
(c >= 0x1100 && c <= 0x115F) || (c >= 0xA960 && c <= 0xA97C)
}

pub(crate) fn cluster_width_joined(s: &str, at: u64, end_raw: u64, is_wide_mode: bool) -> u64 {
let end: u64 = if end_raw > s.len() as u64 {
s.len() as u64
} else {
end_raw
};
if at >= end {
return 0;
}
let d0: Decoded = rt::text::decode_char_bounded(s, at, end);
let c0: u32 = d0.c;
let w0: u64 = scalar_width(c0);
if d0.len == 0 || at + d0.len >= end {
return w0;
}
let mut w: u64 = w0;
let mut has_w: bool = w0 > 0;
let mut is_ri0: bool = c0 >= 0x1F1E6 && c0 <= 0x1F1FF;
let is_hangul_l: bool = is_hangul_lead(c0);
let mut has_linker: bool = is_conjunct_linker(c0);
let mut has_dev_linker: bool = is_devanagari_virama(c0);
let mut should_widen: bool = false;
// Stop strictly at `end` (zero-alloc) so excluded trailing bytes never leak into `base_w`.
// Skip `base_w` when starting on a regional indicator: stdlib scores a lone RI as 2, whereas
// `scalar_width` scores it as 1; flag pairs and VS16 widen directly in the loop below.
let base_w: u64 = if is_wide_mode || is_ri0 {
0
} else {
rt::text::cluster_bounded(s, at, end).width
};
let mut i: u64 = at + d0.len;
while i < end {
let d: Decoded = rt::text::decode_char_bounded(s, i, end);
if d.len == 0 {
break;
}
let c: u32 = d.c;
let cw: u64 = scalar_width(c);
if is_wide_mode && cw > 0 && !is_fitzpatrick(c) && !(has_linker && c == 0x0930) && !(is_hangul_l && c == 0x1160) {
should_widen = true;
}
if c == 0x200D {} else if c == 0xFE0F {
if has_w && w == 1 {
w = 2;
}
} else if c == 0xFE0E {
// Keep standalone text presentation width (do not widen).

} else if is_conjunct_linker(c) {
has_linker = true;
has_dev_linker = is_devanagari_virama(c);
if !has_w && cw > 0 {
w = cw;
has_w = true;
}
} else if is_ri0 && c >= 0x1F1E6 && c <= 0x1F1FF {
if w < 2 {
w = 2;
}
has_w = true;
is_ri0 = false;
} else if !has_w && cw > 0 {
w = cw;
has_w = true;
if has_linker && is_devanagari_base(c) {
has_linker = false;
has_dev_linker = false;
}
} else if is_fitzpatrick(c) {
if !is_wide_mode && base_w == 2 {
w = 2;
}
} else if has_linker && is_devanagari_base(c) && cw > 0 {
if has_dev_linker && c != 0x0930 {
w += cw;
}
has_linker = false;
has_dev_linker = false;
}
i += d.len;
}
if is_wide_mode && should_widen && w < 2 {
w = 2;
}
if !is_wide_mode && base_w > w {
base_w
} else {
w
}
}

#[inline]
pub(crate) fn ui_is_utf8_cont(b: u8) -> bool {
(b & 0xc0) == 0x80
}

/// Byte length (`2` or `3`) of a valid UTF-8 scalar at `s[i]` within `s[..min(lim, s.len())]`
/// verified against `std/unicode.blood` (Unicode 18.0.0) to have grapheme break class `Other` (0)
/// and standalone width `1` (never emoji/`Extended_Pictographic`, `Control`, `Extend`, `ZWJ`,
/// `Prepend`, `SpacingMark`, `Regional_Indicator`, or Hangul; never joins adjacent ASCII,
/// `plain_w1`, or `…`; width `1` under all 4 `WidthMethod`s when standalone), or `0` otherwise.
///
/// Covered ranges:
/// - `U+00A0..=U+02FF` excluding `U+00A9` (©), `U+00AD` (SHY), `U+00AE` (®)
/// - `U+0380..=U+047F`
/// - `U+2010..=U+2027` (dashes, curly quotes, `•`, `…`, etc.) and `U+2039..=U+203A` (`‹`, `›`)
/// - `U+22EF` (`⋯`)
/// - `U+2500..=U+259F` (Box Drawing and Block Elements)
/// - `U+2713` (`✓`), `U+2717` (`✗`)
/// - `U+2800..=U+28FF` (Braille Patterns)
#[inline]
pub(crate) fn ui_plain_w1_len(s: &str, i: u64, lim: u64) -> u64 {
let end: u64 = if lim > s.len() as u64 {
s.len() as u64
} else {
lim
};
if i >= end {
return 0;
}
let b0: u8 = s.as_bytes()[i as usize];
if b0 == 0xe2 {
if end - i >= 3 {
let b1: u8 = s.as_bytes()[(i + 1) as usize];
let b2: u8 = s.as_bytes()[(i + 2) as usize];
if ((b1 == 0x94 || b1 == 0x95 || (b1 >= 0xa0 && b1 <= 0xa3)) && ui_is_utf8_cont(b2)) || (b1 == 0x96 && b2 >= 0x80 && b2 <= 0x9f) || (b1 == 0x80 && ((b2 >= 0x90 && b2 <= 0xa7) || b2 == 0xb9 || b2 == 0xba)) || (b1 == 0x8b && b2 == 0xaf) || (b1 == 0x9c && (b2 == 0x93 || b2 == 0x97)) {
3
} else {
0
}
} else {
0
}
} else if b0 >= 0xc3 && b0 <= 0xd1 {
if (b0 <= 0xcb || b0 >= 0xce) && end - i >= 2 && ui_is_utf8_cont(s.as_bytes()[(i + 1) as usize]) {
2
} else {
0
}
} else if b0 == 0xc2 {
if end - i >= 2 {
let b1: u8 = s.as_bytes()[(i + 1) as usize];
if b1 >= 0xa0 && b1 <= 0xbf && b1 != 0xa9 && b1 != 0xad && b1 != 0xae {
2
} else {
0
}
} else {
0
}
} else {
0
}
}

/// Whether byte `next` (with `lim <= s.len()`) cannot extend a preceding standalone printable
/// ASCII or `plain_w1` scalar under UAX #29.
#[inline]
pub(crate) fn ui_ends_plain_cluster(s: &str, next: u64, lim: u64) -> bool {
next >= lim || s.as_bytes()[next as usize] < 128 || ui_plain_w1_len(s, next, lim) != 0
}

/// Byte length (`1`, `2`, or `3`) of a standalone non-space printable ASCII or `plain_w1` cluster
/// starting at `s[i]` (`b == s.byte(i)`, `i < limit <= s.len()`), or `0` to fall back to
/// `std.text.cluster_bounded`.
#[inline]
pub(crate) fn ui_plain_nonspace_len(s: &str, i: u64, limit: u64, b: u8) -> u64 {
if b > b' ' && b < 127 {
if ui_ends_plain_cluster(s, i + 1, limit) {
1
} else {
0
}
} else if b >= 128 {
let n: u64 = ui_plain_w1_len(s, i, limit);
if n != 0 && ui_ends_plain_cluster(s, i + n, limit) {
n
} else {
0
}
} else {
0
}
}

/// End index of the contiguous printable ASCII (`0x20..0x7f`) run starting at `bs[i]` within
/// `bs[..min(lim, bs.len)]`, scanning 32 bytes per iteration via `std.simd.u8x32` with a scalar
/// tail. Callers must still back up by one byte when `j < bound && bs[j] >= 128u8` and
/// `ui_plain_w1_len(s, j, bound) == 0u64`.
#[inline]
pub(crate) fn ui_ascii_run_end(bs: &[u8], i: u64, lim: u64) -> u64 {
let end: u64 = if lim > bs.len() as u64 {
bs.len() as u64
} else {
lim
};
if i >= end {
return end;
}
let mut j: u64 = i;
if end >= 32 && j <= end.wrapping_sub(32) {
let vlo: U8x32 = U8x32::splat(0x20);
let vhi: U8x32 = U8x32::splat(0x7f);
let lim32: u64 = end.wrapping_sub(32);
while j <= lim32 {
let v: U8x32 = U8x32::load(bs, j as usize);
let bad: u32 = (v.lt(vlo) | v.ge(vhi)).bitmask();
if bad != 0 {
return j.wrapping_add((bad as u64).trailing_zeros() as u64);
}
j = j.wrapping_add(32);
}
}
while j < end {
let b: u8 = bs[j as usize];
if b >= 0x20 && b < 0x7f {
j = j.wrapping_add(1);
} else {
break;
}
}
j
}

/// Cell width of one grapheme cluster `s[at..end]` under `method`. `end_raw` is clamped to
/// `s.len()`; ordinary callers pass whole-cluster UTF-8 scalar boundaries, while truncated prefixes
/// decode lossily via `std.text.decode_char_bounded`.
pub fn cluster_width_with(s: &str, at: u64, end_raw: u64, method: WidthMethod) -> u64 {
let end: u64 = if end_raw > s.len() as u64 {
s.len() as u64
} else {
end_raw
};
if at >= end {
return 0;
}
let span: u64 = end - at;
if span == 1 {
let b: u8 = s.as_bytes()[at as usize];
if b >= b' ' && b < 127 {
return 1;
}
} else if span <= 3 && ui_plain_w1_len(s, at, end) == span {
return 1;
}
let d0: Decoded = rt::text::decode_char_bounded(s, at, end);
let w0: u64 = scalar_width(d0.c);
if d0.len == 0 || at + d0.len >= end {
return w0;
}
if matches!(method, WidthMethod::Wcwidth) {
let mut sum: u64 = w0;
let mut i: u64 = at + d0.len;
while i < end {
let d: Decoded = rt::text::decode_char_bounded(s, i, end);
if d.len == 0 {
break;
}
sum += scalar_width(d.c);
i += d.len;
}
return sum;
}
if matches!(method, WidthMethod::NoZwj) {
let mut sum: u64 = 0;
let mut p: u64 = at;
while p < end {
let mut pe: u64 = p;
while pe < end {
let d: Decoded = rt::text::decode_char_bounded(s, pe, end);
if d.len == 0 || d.c == 0x200D {
break;
}
pe += d.len;
}
if pe > p {
sum += cluster_width_joined(s, p, pe, false);
}
if pe < end {
let dz: Decoded = rt::text::decode_char_bounded(s, pe, end);
if dz.len == 0 {
break;
}
p = pe + dz.len;
} else {
p = end;
}
}
return sum;
}
cluster_width_joined(s, at, end, matches!(method, WidthMethod::UnicodeWide))
}

/// Cell width of `s[from..to]` under `method` with each `'\t'` counting as `tab_width` cells.
/// Totals exceeding `std.u64.MAX` saturate at `std.u64.MAX` instead of trapping.
pub fn str_width_range_with(s: &str, from: u64, to: u64, method: WidthMethod, tab_width: u64) -> u64 {
if from >= to || from >= s.len() as u64 {
return 0;
}
let lim: u64 = if to > s.len() as u64 {
s.len() as u64
} else {
to
};
let bs = s.as_bytes();
let mut i: u64 = from;
let mut total: u64 = 0;
while i < lim {
let b: u8 = bs[i as usize];
if b == b'\t' {
total = total.saturating_add(tab_width);
i += 1;
continue;
}
if b >= b' ' && b < 127 {
let mut j: u64 = ui_ascii_run_end(bs, i, lim);
if j < lim && bs[j as usize] >= 128 && ui_plain_w1_len(s, j, lim) == 0 && j > i {
j -= 1;
}
if j > i {
total = total.saturating_add(j - i);
i = j;
continue;
}
}
if b >= 128 {
let n: u64 = ui_plain_w1_len(s, i, lim);
if n != 0 && ui_ends_plain_cluster(s, i + n, lim) {
total = total.saturating_add(1);
i += n;
continue;
}
}
let cl_end: u64 = rt::text::cluster_bounded(s, i, lim).end;
if cl_end <= i {
break;
}
total = total.saturating_add(cluster_width_with(s, i, cl_end, method));
i = cl_end;
}
total
}

/// Cell width of `s` under `method` (tabs treated as 0 width, matching `std.text.str_width`).
pub fn str_width_with(s: &str, method: WidthMethod) -> u64 {
str_width_range_with(s, 0, s.len() as u64, method, 0)
}

/// One wrapped line within `text`: byte slice `text[start..end]` and its terminal cell width `cols`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TextLine {
pub start: u64,
pub end: u64,
pub cols: u64,
}
rt::shown_piece!(TextLine);
impl std::fmt::Display for TextLine {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "TextLine {{ start: {}, end: {}, cols: {} }}", self.start, self.end, self.cols)
}
}

pub(crate) fn finish_paragraph_cursor(text_len: u64, para_end: u64) -> u64 {
if para_end < text_len {
para_end + 1
} else {
text_len + 1
}
}

/// Whether a precomputed cluster `s[at..cluster_end]` is a standalone single-byte ASCII space
/// (not a space base followed by combining marks or other grapheme extenders, and not a multi-byte
/// cluster such as Prepend + space).
#[inline]
pub(crate) fn is_standalone_space_end(s: &str, at: u64, cluster_end: u64) -> bool {
at < s.len() as u64 && cluster_end > at && cluster_end - at == 1 && s.as_bytes()[at as usize] == b' '
}

/// Whether byte `at` is a standalone ASCII space cluster within `s[..limit]`.
pub(crate) fn is_standalone_space(s: &str, at: u64, limit: u64) -> bool {
let lim: u64 = if limit > s.len() as u64 {
s.len() as u64
} else {
limit
};
if at >= lim || s.as_bytes()[at as usize] != b' ' {
return false;
}
if ui_ends_plain_cluster(s, at + 1, lim) {
return true;
}
rt::text::cluster_bounded(s, at, lim).end - at == 1
}

/// One past the run of standalone ASCII space clusters from byte `from` of `s`, up to `limit`.
pub(crate) fn spaces_end(s: &str, from: u64, limit: u64) -> u64 {
{
let mut i: u64 = from;
loop {
if is_standalone_space(s, i, limit) {
{
i = i + 1;
continue;
};
} else {
break i;
}
}
}
}

/// Like `spaces_end`, stopping once more than `cap` standalone spaces have been observed while
/// still probing against the full `limit` so combining marks at the cutoff are never split.
pub(crate) fn spaces_end_capped(s: &str, from: u64, limit: u64, cap: u64) -> u64 {
{
let mut i: u64 = from;
loop {
if i - from > cap {
break i;
}
if is_standalone_space(s, i, limit) {
{
i = i + 1;
continue;
};
} else {
break i;
}
}
}
}

/// Where one wrapped line ends: the line is the bytes from its start to `end` and takes `cols`
/// cells, and the next line starts at `next` (the text's end when this line is the last).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineBreak {
pub end: u64,
pub next: u64,
pub cols: u64,
}
rt::shown_piece!(LineBreak);
impl std::fmt::Display for LineBreak {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "LineBreak {{ end: {}, next: {}, cols: {} }}", self.end, self.next, self.cols)
}
}

/// **Where a line of wrapped text breaks**: the first line of `s[start..limit]` in at most
/// `max_cols` cells. When `max_cols == 0` on non-empty input, yields an empty line while advancing
/// past one leading space or grapheme cluster so callers always make forward progress.
/// - It breaks at the last run of ASCII spaces that leaves it fitting: it ends before the run
///   and the next line starts after it, so neither holds the spaces they broke at.
/// - Spaces that end the text stay on its last line when they fit and are dropped when not.
///   Spaces that start a line are kept, as many as fit; if the immediately following word alone
///   fits within `max_cols`, it starts on the next line instead of being split mid-word.
/// - A word wider than the line breaks after its last grapheme cluster that fits (UAX #29), and
///   a cluster wider than the line takes a line to itself (dropping any immediately following run
///   of standalone spaces so no spurious blank/space line is emitted).
/// `limit` is clamped to `s.len()` and reversed ranges (`start >= limit`) yield an empty break at
/// the clamped endpoint. Measures grapheme clusters with `method`.
pub fn wrap_break_with(s: &str, start: u64, limit: u64, max_cols: u64, method: WidthMethod) -> LineBreak {
wrap_break_inner(s, start, limit, max_cols, method, false)
}

/// Whether `i` reaches `limit` or, when `stop_at_nl` is set, starts an LF or CRLF line break.
pub(crate) fn at_wrap_end(s: &str, i: u64, limit: u64, stop_at_nl: bool) -> bool {
if i >= limit {
true
} else if !stop_at_nl {
false
} else {
let b: u8 = s.as_bytes()[i as usize];
b == b'\n' || (b == b'\r' && i + 1 < limit && s.as_bytes()[(i + 1) as usize] == b'\n')
}
}

/// Whether the remainder of the non-space word at `from` (with `start_w <= max_cols` cells already
/// counted) fits within `max_cols` cells, stopping at the first standalone ASCII space, wrap end,
/// or width overflow.
pub(crate) fn word_fits_alone(s: &str, from: u64, limit: u64, start_w: u64, max_cols: u64, method: WidthMethod, stop_at_nl: bool) -> bool {
let mut p: u64 = from;
let mut w: u64 = start_w;
while !at_wrap_end(s, p, limit, stop_at_nl) {
let b: u8 = s.as_bytes()[p as usize];
if b == b' ' && is_standalone_space(s, p, limit) {
return true;
}
let fast: u64 = ui_plain_nonspace_len(s, p, limit, b);
if fast != 0 {
if 1 > max_cols - w {
return false;
}
w += 1;
p += fast;
continue;
}
let cl_end: u64 = rt::text::cluster_bounded(s, p, limit).end;
if cl_end <= p {
return true;
}
let cw: u64 = if cl_end - p == 1 && b >= b' ' && b < 127 {
1
} else {
cluster_width_with(s, p, cl_end, method)
};
if cw > max_cols - w {
return false;
}
w += cw;
p = cl_end;
}
true
}

pub(crate) fn wrap_break_inner(s: &str, start: u64, limit_raw: u64, max_cols: u64, method: WidthMethod, stop_at_nl: bool) -> LineBreak {
let limit: u64 = if limit_raw > s.len() as u64 {
s.len() as u64
} else {
limit_raw
};
if start >= limit {
return LineBreak { end: limit, next: limit, cols: 0 };
}
if max_cols == 0 {
let next: u64 = rt::text::cluster_bounded(s, start, limit).end;
return LineBreak { end: start, next, cols: 0 };
}
{
let (mut i, mut col, mut has_break, mut break_end, mut break_next, mut break_col, mut indent_break): (u64, u64, bool, u64, u64, u64, bool) = (start, 0, false, start, start, 0, false);
loop {
if at_wrap_end(s, i, limit, stop_at_nl) {
break LineBreak { end: i, next: i, cols: col };
} else if s.as_bytes()[i as usize] == b' ' && is_standalone_space(s, i, limit) {
let sp_end: u64 = if col == 0 {
spaces_end_capped(s, i, limit, max_cols)
} else {
spaces_end(s, i, limit)
};
let fits: bool = (sp_end - i) <= max_cols - col;
if fits && at_wrap_end(s, sp_end, limit, stop_at_nl) {
{
(i, col) = (sp_end, col + (sp_end - i));
continue;
};
} else if fits && col == 0 {
let sp_w: u64 = sp_end - i;
{
(i, col, has_break, break_end, break_next, break_col, indent_break) = (sp_end, sp_w, true, sp_end, sp_end, sp_w, true);
continue;
};
} else if fits {
{
(i, col, has_break, break_end, break_next, break_col, indent_break) = (sp_end, col + (sp_end - i), true, i, sp_end, col, false);
continue;
};
} else if col > 0 {
break LineBreak { end: i, next: sp_end, cols: col };
} else {
break LineBreak { end: i + max_cols, next: i + max_cols, cols: max_cols };
}
} else {
let b: u8 = s.as_bytes()[i as usize];
let fast: u64 = ui_plain_nonspace_len(s, i, limit, b);
let cl_end: u64 = if fast != 0 {
i + fast
} else {
rt::text::cluster_bounded(s, i, limit).end
};
let cw: u64 = if fast != 0 || (cl_end - i == 1 && b >= b' ' && b < 127) {
1
} else {
cluster_width_with(s, i, cl_end, method)
};
if cw <= max_cols - col {
{
(i, col) = (cl_end, col + cw);
continue;
};
} else if has_break && !indent_break {
break LineBreak { end: break_end, next: break_next, cols: break_col };
} else if has_break && cw <= max_cols - (col - break_col) && word_fits_alone(s, cl_end, limit, (col - break_col) + cw, max_cols, method, stop_at_nl) {
break LineBreak { end: break_end, next: break_next, cols: break_col };
} else if col == 0 {
let next: u64 = spaces_end(s, cl_end, limit);
break LineBreak { end: cl_end, next, cols: cw };
} else {
break LineBreak { end: i, next: i, cols: col };
}
}
}
}
}

/// Where the first wrapped line of `s[start..limit]` breaks within `max_cols` cells under
/// `WidthMethod.Unicode`; see `wrap_break_with` for the full breaking and clamping contract.
pub fn wrap_break(s: &str, start: u64, limit: u64, max_cols: u64) -> LineBreak {
wrap_break_with(s, start, limit, max_cols, WidthMethod::Unicode)
}

/// Steps one wrapped line of `text` starting at byte `at` (`0` initially), advancing `at` to the
/// next line's start (or `text.len() + 1` once all lines have been yielded). A newline ends a
/// paragraph (a CR before it is dropped), `max_cols == 0` yields each unwrapped paragraph, and
/// when `max_cols > 0` a paragraph wider than it breaks as `wrap_break_with` says. Measures
/// grapheme clusters with `method`.
pub fn next_wrapped_line_with(text: &str, max_cols: u64, at: &mut u64, method: WidthMethod) -> TextLine {
if *at > text.len() as u64 {
TextLine { start: text.len() as u64, end: text.len() as u64, cols: 0 }
} else if max_cols == 0 {
let line_start: u64 = *at;
let para_end: u64 = rt::bytes::find_byte(text.as_bytes(), line_start, text.len() as u64, b'\n');
let content_end: u64 = if para_end < text.len() as u64 && para_end > line_start && text.as_bytes()[(para_end - 1) as usize] == b'\r' {
para_end - 1
} else {
para_end
};
let cols: u64 = str_width_range_with(text, line_start, content_end, method, 0);
*at = finish_paragraph_cursor(text.len() as u64, para_end);
TextLine { start: line_start, end: content_end, cols }
} else {
let line_start: u64 = *at;
// Stop at the first line break or width overflow so callers avoid scanning to the end of
// long paragraphs on every wrapped line. Under UAX #29 no cluster crosses CR or LF.
let b: LineBreak = wrap_break_inner(text, line_start, text.len() as u64, max_cols, method, true);
*at = if b.next >= text.len() as u64 {
text.len() as u64 + 1
} else if text.as_bytes()[b.next as usize] == b'\n' {
b.next + 1
} else if text.as_bytes()[b.next as usize] == b'\r' && b.next + 1 < text.len() as u64 && text.as_bytes()[(b.next + 1) as usize] == b'\n' {
b.next + 2
} else {
b.next
};
TextLine { start: line_start, end: b.end, cols: b.cols }
}
}

/// Steps one wrapped line of `text` from byte `at` under `WidthMethod.Unicode`; see
/// `next_wrapped_line_with` for the full cursor, newline, and breaking contract.
pub fn next_wrapped_line(text: &str, max_cols: u64, at: &mut u64) -> TextLine {
next_wrapped_line_with(text, max_cols, at, WidthMethod::Unicode)
}

/// Which part of a too-long text gives way to `…` in `ui.tokens.fit`: the end (`Right`, for names and
/// prose), the start (`Left`, for paths whose last segment matters) or the middle (`Middle`, for
/// names that differ at both ends).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
Right,
Left,
Middle,
}
rt::shown_piece!(Cut);
impl std::fmt::Display for Cut {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Cut::Right => f.write_str("Cut.Right"),
Cut::Left => f.write_str("Cut.Left"),
Cut::Middle => f.write_str("Cut.Middle"),
}
}
}

/// `s` in at most `w` cells: whole when it fits, else cut at grapheme cluster boundaries with one
/// `…` where `ui.tokens.trim_with` says, so a cut never reads as a whole word. `w == 0` gives `""`; a wide
/// cluster that would straddle the edge goes too, so the result may be a cell short of `w`.
/// Measures grapheme clusters with `method`.
pub fn fit_with(s: &str, w: u64, cut: Cut, method: WidthMethod) -> Str {
let t: Trim = trim_with(s, 0, s.len() as u64, w, cut, method);
if t.dots {
let cap: u64 = t.head + 3 + (s.len() as u64 - t.tail);
let mut out: Str = Str::with_capacity(cap as usize);
if t.head > 0 {
out.push_str(&s[..t.head as usize]);
}
out.push_str("…");
if t.tail < s.len() as u64 {
out.push_str(&s[t.tail as usize..s.len()]);
}
out
} else if t.head == s.len() as u64 {
rt::owned(&s)
} else {
Str::new()
}
}

/// `s` fitted into at most `w` cells under `WidthMethod.Unicode`; see `fit_with` for the full
/// truncation contract.
pub fn fit(s: &str, w: u64, cut: Cut) -> Str {
fit_with(s, w, cut, WidthMethod::Unicode)
}
