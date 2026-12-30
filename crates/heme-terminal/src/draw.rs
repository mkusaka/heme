//! `pkg/terminal/draw.blood`.
use crate::*;

#[inline]
pub(crate) fn tg_blank_wide_left(g: &mut Grid, base: u64, col: u64) -> bool {
if col == 0 || unpack_width(g.next_a[(base + col) as usize]) != 0 {
return false;
}
let mut dirty: bool = false;
let mut k: u64 = col;
while k > 0 {
k = k - 1;
let kw: u8 = unpack_width(g.next_a[(base + k) as usize]);
if tb_blank_keep_bg(g, base + k) {
dirty = true;
}
if kw != 0 {
break;
}
}
dirty
}

#[inline]
pub(crate) fn tg_blank_wide_right(g: &mut Grid, base: u64, col: u64, cols: u64) -> bool {
let mut k: u64 = col + 1;
if k >= cols || unpack_width(g.next_a[(base + k) as usize]) != 0 {
return false;
}
let mut dirty: bool = false;
while k < cols && unpack_width(g.next_a[(base + k) as usize]) == 0 {
if tb_blank_keep_bg(g, base + k) {
dirty = true;
}
k += 1;
}
dirty
}

/// Writes an in-clip width-1 cell `(new_a, new_b)` at `(col, row)`, blanking any split wide partner(s).
pub(crate) fn tg_put_w1_in_clip(g: &mut Grid, col: u64, row: u64, new_a: u64, new_b: u64) {
let base: u64 = row * g.cols;
let idx: u64 = base + col;
let oa: u64 = g.next_a[idx as usize];
let ob: u64 = g.next_b[idx as usize];
let ow: u8 = unpack_width(oa);
let p_dirty: bool = if ow == 1 {
false
} else {
let ld: bool = tg_blank_wide_left(g, base, col);
let rd: bool = { let cols = g.cols; tg_blank_wide_right(g, base, col, cols) };
ld || rd
};
let c_dirty: bool = if oa != new_a || ob != new_b {
g.next_a[idx as usize] = new_a;
g.next_b[idx as usize] = new_b;
true
} else {
false
};
if p_dirty || c_dirty {
mark_row_damaged(g, row);
}
}

/// Writes an in-clip width-2 cell spanning `(col, col + 1)` on `row`, blanking split wide neighbors.
pub(crate) fn tg_put_w2_in_clip(g: &mut Grid, col: u64, row: u64, a0: u64, a1: u64, new_b: u64) {
let base: u64 = row * g.cols;
let idx0: u64 = base + col;
let idx1: u64 = idx0 + 1;
let oa0: u64 = g.next_a[idx0 as usize];
let ob0: u64 = g.next_b[idx0 as usize];
let oa1: u64 = g.next_a[idx1 as usize];
let ob1: u64 = g.next_b[idx1 as usize];
let left_dirty: bool = tg_blank_wide_left(g, base, col);
let right_dirty: bool = { let item_3__ = col + 1; let cols = g.cols; tg_blank_wide_right(g, base, item_3__, cols) };
let body_dirty: bool = if oa0 != a0 || ob0 != new_b || oa1 != a1 || ob1 != new_b {
g.next_a[idx0 as usize] = a0;
g.next_b[idx0 as usize] = new_b;
g.next_a[idx1 as usize] = a1;
g.next_b[idx1 as usize] = new_b;
true
} else {
false
};
if left_dirty || right_dirty || body_dirty {
mark_row_damaged(g, row);
}
}

/// Writes an in-clip wide cell spanning `[col, col + w)` (`w >= 2`) with a width-2 leader and `w - 1`
/// width-0 continuation cells, blanking any split wide neighbors.
pub(crate) fn tg_put_wide_in_clip(g: &mut Grid, col: u64, row: u64, w: u64, gl: u32, attr_bits: u64, new_b: u64) {
let a0: u64 = heme_ui_tokens::cell_a(gl as u64, attr_bits, 2);
if w == 2 {
tg_put_w2_in_clip(g, col, row, a0, attr_bits, new_b);
return;
}
let base: u64 = row * g.cols;
let mut dirty: bool = tg_blank_wide_left(g, base, col);
if { let item_4__ = col + w - 1; let cols = g.cols; tg_blank_wide_right(g, base, item_4__, cols) } {
dirty = true;
}
for k in 0..w {
let idx: u64 = base + col + k;
let na: u64 = if k == 0 {
a0
} else {
attr_bits
};
if g.next_a[idx as usize] != na || g.next_b[idx as usize] != new_b {
g.next_a[idx as usize] = na;
g.next_b[idx as usize] = new_b;
dirty = true;
}
}
if dirty {
mark_row_damaged(g, row);
}
}

/// For a nonempty clip, blank a lone visible half or return true to draw the pair.
/// The trailing column can be zero when a signed draw starts at -1.
pub(crate) fn tg_clip_wide(g: &mut Grid, tail: u64, row: u64, attr_bits: u64, pb: u64, cx0: u64, cx1: u64) -> bool {
if tail == cx0 || tail == cx1 {
let visible: u64 = if tail == cx0 {
cx0
} else {
cx1 - 1
};
tg_put_w1_in_clip(g, visible, row, heme_ui_tokens::cell_a(32, attr_bits, 1), pb);
false
} else {
tail > cx0 && tail < cx1
}
}

/// The emoji of U+2600..U+27BF that default to text presentation (Emoji, not
/// Emoji_Presentation), as `first, last` pairs: `char_width` counts them narrow, and terminals
/// with an emoji font draw them two cells wide.
pub(crate) const TEXT_EMOJI: [u32; 96] = [0x2600, 0x2604, 0x260e, 0x260e, 0x2611, 0x2611, 0x2618, 0x2618, 0x261d, 0x261d, 0x2620, 0x2620, 0x2622, 0x2623, 0x2626, 0x2626, 0x262a, 0x262a, 0x262e, 0x262f, 0x2638, 0x263a, 0x2640, 0x2640, 0x2642, 0x2642, 0x265f, 0x2660, 0x2663, 0x2663, 0x2665, 0x2666, 0x2668, 0x2668, 0x267b, 0x267b, 0x267e, 0x267e, 0x2692, 0x2692, 0x2694, 0x2697, 0x2699, 0x2699, 0x269b, 0x269c, 0x26a0, 0x26a0, 0x26a7, 0x26a7, 0x26b0, 0x26b1, 0x26c8, 0x26c8, 0x26cf, 0x26cf, 0x26d1, 0x26d1, 0x26d3, 0x26d3, 0x26e9, 0x26e9, 0x26f0, 0x26f1, 0x26f4, 0x26f4, 0x26f7, 0x26f9, 0x2702, 0x2702, 0x2708, 0x2709, 0x270c, 0x270d, 0x270f, 0x270f, 0x2712, 0x2712, 0x2714, 0x2714, 0x2716, 0x2716, 0x271d, 0x271d, 0x2721, 0x2721, 0x2733, 0x2734, 0x2744, 0x2744, 0x2747, 0x2747, 0x2763, 0x2764, 0x27a1, 0x27a1];

/// Whether terminals disagree on how many cells scalar `c` takes on its own: an emoji that
/// defaults to text presentation, a lone regional indicator, or a private-use icon (Nerd Fonts).
/// Such a scalar is drawn as a pooled cluster, like a multi-scalar one, so the encoder places
/// the cell after it with an absolute move and a disagreement shifts no later cell. Plain
/// dingbats (`✓`, `❚`) are not among them. (Kept here because `std.text` currently exposes
/// cell width, not text-presentation emoji, regional-indicator, or private-use classes.)
pub(crate) fn width_uncertain(c: u32) -> bool {
if c >= 0x2600 && c <= 0x27bf {
{
let mut i: u64 = 0;
loop {
if i == 96 {
break false;
}
if c >= TEXT_EMOJI[i as usize] && c <= TEXT_EMOJI[(i + 1) as usize] {
break true;
} else {
{
i = i + 2;
continue;
};
}
}
}
} else {
(c >= 0x1f1e6 && c <= 0x1f1ff) || (c >= 0xe000 && c <= 0xf8ff) || (c >= 0xf0000 && c <= 0x10fffd)
}
}

pub(crate) fn tg_blank_visible_span(g: &mut Grid, lo: u64, hi: u64, row: u64, attr_bits: u64, pb: u64) {
let sp: u64 = heme_ui_tokens::cell_a(32, attr_bits, 1);
let mut c: u64 = lo;
while c < hi {
tg_put_w1_in_clip(g, c, row, sp, pb);
c += 1;
}
}

pub(crate) fn tg_put_cluster_on_row(g: &mut Grid, col: u64, row: u64, s: &str, at: u64, end: u64, w: u64, attr_bits: u64, pb: u64, cx0: u64, cx1: u64) {
if col >= cx1 || w == 0 {
return;
}
let draw: bool = if w == 1 {
col >= cx0
} else if w == 2 {
tg_clip_wide(g, col + 1, row, attr_bits, pb, cx0, cx1)
} else if col >= cx0 && w <= cx1 && col <= cx1 - w {
true
} else {
if col >= cx0 || w > cx0 - col {
let lo: u64 = if col > cx0 {
col
} else {
cx0
};
let hi: u64 = if w <= cx1 && col <= cx1 - w {
col + w
} else {
cx1
};
tg_blank_visible_span(g, lo, hi, row, attr_bits, pb);
}
false
};
if draw {
let gl: u32 = if w <= 2 && end - at == rt::text::scalar_len(s.as_bytes()[at as usize]) {
let sc: u32 = rt::text::scalar_at(s, at);
if !width_uncertain(sc) {
sc
} else {
pool_intern(&mut g.pool, &s[at as usize..end as usize])
}
} else {
pool_intern(&mut g.pool, &s[at as usize..end as usize])
};
if w == 1 {
tg_put_w1_in_clip(g, col, row, heme_ui_tokens::cell_a(gl as u64, attr_bits, 1), pb);
} else {
tg_put_wide_in_clip(g, col, row, w, gl, attr_bits, pb);
}
}
}

/// Returns `sc` directly when its width is unambiguous, or interns its UTF-8 encoding in `g.pool`
/// so the encoder repositions explicitly afterward (matching `tg_put_cluster_on_row`).
pub(crate) fn tg_scalar_glyph(g: &mut Grid, sc: u32) -> u32 {
if !width_uncertain(sc) {
return sc;
}
pool_intern(&mut g.pool, &rt::text::from_scalar(sc))
}

/// Draws Unicode scalar `ch` at `(col, row)`, clipped by `g.clip`.
pub fn put_char(g: &mut Grid, col: u64, row: u64, ch: u32, style: Style) {
let sc: u32 = ch as u64 as u32;
let w: u64 = if ch >= 0x20 && ch < 0x7f {
1
} else {
heme_ui_tokens::scalar_width(sc)
};
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = cy0 + g.clip.h as u64;
let cx0: u64 = g.clip.x as u64;
let cx1: u64 = cx0 + g.clip.w as u64;
if w > 0 && row >= cy0 && row < cy1 && cx0 < cx1 {
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
if w == 1 {
if col >= cx0 && col < cx1 {
let gl: u32 = tg_scalar_glyph(g, sc);
tg_put_w1_in_clip(g, col, row, heme_ui_tokens::cell_a(gl as u64, attr_bits, 1), pb);
}
} else if col < cx1 && tg_clip_wide(g, col + 1, row, attr_bits, pb, cx0, cx1) {
let gl: u32 = tg_scalar_glyph(g, sc);
tg_put_w2_in_clip(g, col, row, heme_ui_tokens::cell_a(gl as u64, attr_bits, 2), attr_bits, pb);
}
}
}

/// Draws the first extended grapheme cluster of `cluster` at `(col, row)`, obeying `g.width_method`
/// and interning in `g.pool` when multi-scalar.
pub fn put_grapheme(g: &mut Grid, col: u64, row: u64, cluster: &str, style: Style) {
if !cluster.is_empty() {
let cl: Cluster = rt::text::cluster_at(cluster, 0);
let _ = tg_put_str_span(g, col, row, None, cluster, 0, cl.end, style);
}
}

#[inline]
pub(crate) fn tg_is_utf8_cont(b: u8) -> bool {
(b & 0xc0) == 0x80
}

/// Byte-slice core of `tg_plain_w1_len`, validating UTF-8 continuation bytes so ill-formed raw
/// sequences return `0` and fall through to the lossy cluster path.
#[inline]
pub(crate) fn tg_plain_w1_bytes(bs: &[u8], i: u64) -> u64 {
if i >= bs.len() as u64 {
return 0;
}
let b0: u8 = bs[i as usize];
if b0 >= 0xc3 && b0 <= 0xd1 {
if (b0 <= 0xcb || b0 >= 0xce) && i + 1 < bs.len() as u64 && tg_is_utf8_cont(bs[(i + 1) as usize]) {
2
} else {
0
}
} else if b0 == 0xc2 {
if i + 1 < bs.len() as u64 {
let b1: u8 = bs[(i + 1) as usize];
if b1 >= 0xa0 && b1 <= 0xbf && b1 != 0xa9 && b1 != 0xad && b1 != 0xae {
2
} else {
0
}
} else {
0
}
} else if b0 == 0xe2 && i + 2 < bs.len() as u64 {
let b1: u8 = bs[(i + 1) as usize];
let b2: u8 = bs[(i + 2) as usize];
if ((b1 == 0x94 || b1 == 0x95) && tg_is_utf8_cont(b2)) || (b1 == 0x96 && b2 >= 0x80 && b2 <= 0x9f) {
3
} else {
0
}
} else {
0
}
}

/// Byte length (`2` or `3`) of a UTF-8 scalar at `s[i]` in a range verified against
/// `std/unicode.blood` to have grapheme class `Other` (0), width 1, and `!width_uncertain`
/// (`U+00A0..U+02FF` excluding `U+00A9`, `U+00AD`, `U+00AE`; `U+0380..U+047F`; `U+2500..U+259F`),
/// or `0` otherwise.
#[inline]
pub(crate) fn tg_plain_w1_len(s: &str, i: u64) -> u64 {
tg_plain_w1_bytes(s.as_bytes(), i)
}

/// Where the run of printable ASCII starting at `s[i]` ends: each byte in it is followed by
/// another ASCII byte, a non-joining plain width-1 scalar, or the end of `s` (a byte before
/// anything else may start a cluster with it), and it is at most `room` bytes.
#[inline]
pub(crate) fn tg_ascii_run_end(s: &str, i: u64, room: u64, bound: u64) -> u64 {
let bnd = if bound < s.len() as u64 {
bound
} else {
s.len() as u64
};
let lim: u64 = if room < bnd.wrapping_sub(i) {
i.wrapping_add(room)
} else {
bnd
};
let bs = s.as_bytes();
let mut j: u64 = i;
if lim >= 32 {
let vlo = U8x32::splat(0x20);
let vhi = U8x32::splat(0x7f);
let lim32: u64 = lim.wrapping_sub(32);
while j <= lim32 {
let v = U8x32::load(bs, j as usize);
let bad: u32 = v.lt(vlo).bitmask() | v.ge(vhi).bitmask();
if bad != 0 {
j = j.wrapping_add((bad as u64).trailing_zeros() as u64);
break;
}
j = j.wrapping_add(32);
}
}
while j < lim {
let b: u8 = s.as_bytes()[j as usize];
if b >= b' ' && b < 127 {
j = j.wrapping_add(1);
} else {
break;
}
}
if j < bnd && s.as_bytes()[j as usize] >= 128 && tg_plain_w1_len(s, j) == 0 && j > i {
j.wrapping_sub(1)
} else {
j
}
}

/// Writes the ASCII bytes `s[from..to]` as width-1 cells from column `x` of `row`, clipped to
/// columns `cx0..cx1`, as `tg_put_w1_in_clip` would one by one: a wide glyph split by a cell
/// has its other half blanked while preserving its background, and the row is marked damaged
/// when a cell changed.
///
/// At `let dirty: bool = {`: The row is borrowed once and written in place; a cell a call
/// (four `buf` reads and writes and the damage mark) cost about 75 instructions a cell.
pub(crate) fn tg_put_ascii(g: &mut Grid, x: u64, row: u64, s: &str, from: u64, to: u64, attr_bits: u64, pb: u64, cx0: u64, cx1: u64) {
let cols: u64 = g.cols;
let lo: u64 = if x > cx0 {
x
} else {
cx0
};
let span: u64 = to - from;
let right: u64 = if span > 0xffff_ffff_ffff_ffff - x {
0xffff_ffff_ffff_ffff
} else {
x + span
};
let hi: u64 = right.min(cx1).min(cols);
if lo < hi && row < g.rows {
let style_a: u64 = heme_ui_tokens::cell_a(0, attr_bits, 1);
let start: u64 = row * cols;
let s_base: u64 = from + (lo - x);
let len: u64 = hi - lo;
let dirty: bool = {
let na = &mut g.next_a[start as usize..(start + cols) as usize];
let nb = &mut g.next_b[start as usize..(start + cols) as usize];
if cols <= na.len() as u64 && cols <= nb.len() as u64 {
let mut d: u64 = 0;
if lo > 0 && unpack_width(na[lo as usize]) == 0 {
let mut k: u64 = lo;
while k > 0 {
k = k - 1;
let kw: u8 = unpack_width(na[k as usize]);
let keep_b: u64 = nb[k as usize] & BACKGROUND_MASK;
d = d | (na[k as usize] ^ BLANK_A) | (nb[k as usize] ^ keep_b);
na[k as usize] = BLANK_A;
nb[k as usize] = keep_b;
if kw != 0 {
break;
}
}
}
if hi < cols && unpack_width(na[hi as usize]) == 0 {
let mut k: u64 = hi;
while k < cols && unpack_width(na[k as usize]) == 0 {
let keep_b: u64 = nb[k as usize] & BACKGROUND_MASK;
d = d | (na[k as usize] ^ BLANK_A) | (nb[k as usize] ^ keep_b);
na[k as usize] = BLANK_A;
nb[k as usize] = keep_b;
k += 1;
}
}
for k in 0..len {
let c: u64 = lo + k;
let new_a: u64 = s.as_bytes()[(s_base + k) as usize] as u64 | style_a;
d = d | (na[c as usize] ^ new_a) | (nb[c as usize] ^ pb);
na[c as usize] = new_a;
nb[c as usize] = pb;
}
d != 0
} else {
false
}
};
if dirty {
mark_row_damaged(g, row);
}
}
}

#[inline]
pub(crate) fn tg_is_zwj(s: &str, i: u64, end: u64) -> bool {
i + 2 < end && s.as_bytes()[i as usize] == 0xe2 && s.as_bytes()[(i + 1) as usize] == 0x80 && s.as_bytes()[(i + 2) as usize] == 0x8d
}

/// Yields the next drawable cell piece `(p_start, p_end, p_width, next_p)` inside one already-segmented
/// grapheme cluster `s[p0..min(cl_end0, s.len)]` under `method`. Keeps trailing zero-width combining
/// marks attached to their base in `Wcwidth` (stopping before ZWJ), splits `NoZwj` on ZWJ, and keeps
/// whole clusters intact in `Unicode` / `UnicodeWide`.
pub fn next_cluster_piece(s: &str, p0: u64, cl_end0: u64, method: heme_ui_tokens::WidthMethod) -> (u64, u64, u64, u64) {
let cl_end = if cl_end0 > s.len() as u64 {
s.len() as u64
} else {
cl_end0
};
if p0 >= cl_end {
return (cl_end, cl_end, 0, cl_end);
}
let d0: Decoded = rt::text::decode_char_bounded(s, p0, cl_end);
if d0.len == 0 || p0 + d0.len >= cl_end {
return (p0, cl_end, heme_ui_tokens::scalar_width(d0.c), cl_end);
}
if matches!(method, heme_ui_tokens::WidthMethod::Wcwidth) {
let mut p: u64 = p0;
while p < cl_end {
let d: Decoded = rt::text::decode_char_bounded(s, p, cl_end);
if d.len == 0 {
break;
}
let w: u64 = heme_ui_tokens::scalar_width(d.c);
let mut pe: u64 = p + d.len;
if w > 0 {
while pe < cl_end {
let dn: Decoded = rt::text::decode_char_bounded(s, pe, cl_end);
if dn.len == 0 || dn.c == 0x200D || heme_ui_tokens::scalar_width(dn.c) != 0 {
break;
}
pe = pe + dn.len;
}
return (p, pe, w, pe);
}
p = pe;
}
return (cl_end, cl_end, 0, cl_end);
}
if matches!(method, heme_ui_tokens::WidthMethod::NoZwj) {
let mut p: u64 = p0;
while tg_is_zwj(s, p, cl_end) {
p += 3;
}
if p >= cl_end {
return (cl_end, cl_end, 0, cl_end);
}
let mut pe: u64 = p;
let mut first_len: u64 = 0;
while pe < cl_end && !tg_is_zwj(s, pe, cl_end) {
let d: Decoded = rt::text::decode_char_bounded(s, pe, cl_end);
if d.len == 0 {
break;
}
if first_len == 0 {
first_len = d.len;
}
pe = pe + d.len;
}
let cw: u64 = if pe == p + first_len {
heme_ui_tokens::scalar_width(rt::text::decode_char_bounded(s, p, cl_end).c)
} else {
heme_ui_tokens::cluster_width_with(s, p, pe, heme_ui_tokens::WidthMethod::Unicode)
};
let next_p: u64 = if tg_is_zwj(s, pe, cl_end) {
pe + 3
} else {
pe
};
return (p, pe, cw, next_p);
}
let cw = heme_ui_tokens::cluster_width_with(s, p0, cl_end, method);
(p0, cl_end, cw, cl_end)
}

pub(crate) fn tg_put_str_limit(g: &mut Grid, col: u64, row: u64, limit: Option<u64>, s: &str, style: Style) -> u64 {
tg_put_str_span(g, col, row, limit, s, 0, s.len() as u64, style)
}

pub(crate) fn tg_put_str_span(g: &mut Grid, col: u64, row: u64, limit: Option<u64>, s: &str, from: u64, to0: u64, style: Style) -> u64 {
let to = if to0 > s.len() as u64 {
s.len() as u64
} else {
to0
};
if from >= to {
return col;
}
if !rt::text::is_char_boundary(s, from) || !rt::text::is_char_boundary(s, to) {
return col;
}
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = cy0 + g.clip.h as u64;
let cx0: u64 = g.clip.x as u64;
let cx1: u64 = cx0 + g.clip.w as u64;
let visible_row: bool = row >= cy0 && row < cy1 && cx0 < cx1;
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
{
let (mut i, mut x): (u64, u64) = (from, col);
loop {
if i >= to {
break x;
} else if let Some(lim) = limit && x >= lim {
break x;
} else {
let b: u8 = s.as_bytes()[i as usize];
if b >= b' ' && b < 127 && (i + 1 >= to || s.as_bytes()[(i + 1) as usize] < 128 || tg_plain_w1_len(s, i + 1) != 0) {
let rem_b: u64 = to - i;
let lim_r: u64 = match limit {
Some(lim) => lim - x,
None => rem_b,
};
let room: u64 = if lim_r < rem_b {
lim_r
} else {
rem_b
};
let end: u64 = tg_ascii_run_end(s, i, room, to);
if visible_row {
tg_put_ascii(g, x, row, s, i, end, attr_bits, pb, cx0, cx1);
}
{
(i, x) = (end, tg_sat_add(x, end - i));
continue;
};
} else {
let n: u64 = if b >= 128 {
tg_plain_w1_len(s, i)
} else {
0
};
if n != 0 && i + n <= to && (i + n >= to || s.as_bytes()[(i + n) as usize] < 128 || tg_plain_w1_len(s, i + n) != 0) {
if visible_row && x >= cx0 && x < cx1 {
let cp: u64 = if n == 2 {
((b as u64 & 0x1f) << 6) | (s.as_bytes()[(i + 1) as usize] as u64 & 0x3f)
} else {
((b as u64 & 0x0f) << 12) | ((s.as_bytes()[(i + 1) as usize] as u64 & 0x3f) << 6) | (s.as_bytes()[(i + 2) as usize] as u64 & 0x3f)
};
tg_put_w1_in_clip(g, x, row, heme_ui_tokens::cell_a(cp, attr_bits, 1), pb);
}
{
(i, x) = (i + n, tg_sat_add(x, 1));
continue;
};
}
let cl_end: u64 = rt::text::cluster_bounded(s, i, to).end;
if cl_end <= i {
break x;
}
let (nx, stopped) = {
let (mut p, mut cx): (u64, u64) = (i, x);
loop {
if p >= cl_end {
break (cx, false);
}
let (ps, pe, cw, next_p) = next_cluster_piece(s, p, cl_end, g.width_method);
if cw == 0 {
{
p = next_p;
continue;
};
} else if let Some(lim) = limit && (cx >= lim || lim - cx < cw) {
break (cx, true);
} else {
if visible_row && 0xffff_ffff_ffff_ffff - cx >= cw {
tg_put_cluster_on_row(g, cx, row, s, ps, pe, cw, attr_bits, pb, cx0, cx1);
}
{
(p, cx) = (next_p, tg_sat_add(cx, cw));
continue;
};
}
}
};
if stopped {
break nx;
}
{
(i, x) = (cl_end, nx);
continue;
};
}
}
}
}
}

/// Draws `s` starting at `(col, row)` clipped by `g.clip` and returns `col + str_width(s)`.
pub fn put_str(g: &mut Grid, col: u64, row: u64, s: &str, style: Style) -> u64 {
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = cy0 + g.clip.h as u64;
if row < cy0 || row >= cy1 || g.clip.w == 0 {
tg_sat_add(col, heme_ui_tokens::str_width_with(s, g.width_method))
} else {
tg_put_str_limit(g, col, row, None, s, style)
}
}

pub(crate) fn tg_sat_add(a: u64, b: u64) -> u64 {
if b > 0xffff_ffff_ffff_ffff - a {
0xffff_ffff_ffff_ffff
} else {
a + b
}
}

pub(crate) fn tg_sat_add_i64(a: i64, b: u64) -> i64 {
let max_i = i64::MAX;
let half = max_i as u64;
if a >= 0 {
let room = (max_i - a) as u64;
if b >= room {
max_i
} else {
a + b as i64
}
} else {
let room = half + (-(a + 1)) as u64 + 1;
if b >= room {
max_i
} else if b <= half {
a + b as i64
} else {
(a + max_i) + (b - half) as i64
}
}
}

/// Draws `s[from..to]` at `(col, row)` in at most `max_cols` cells without heap-allocating `s` (slicing only pooled clusters).
/// Returns `col` without drawing when `from` or clamped `to` does not lie on a UTF-8 scalar boundary.
pub fn put_str_range(g: &mut Grid, col: u64, row: u64, max_cols: u64, s: &str, from: u64, to: u64, style: Style) -> u64 {
tg_put_str_span(g, col, row, Some(tg_sat_add(col, max_cols)), s, from, to, style)
}

/// Draws `s` at `(col, row)` stopping before any cluster whose right edge would exceed `col + max_cols`.
pub fn put_str_clipped(g: &mut Grid, col: u64, row: u64, max_cols: u64, s: &str, style: Style) -> u64 {
tg_put_str_limit(g, col, row, Some(tg_sat_add(col, max_cols)), s, style)
}

/// Draws `s` at `(col, row)` in at most `max_cols` cells, cut by `ui.fit` with `…` where it doesn't
/// fit (`put_str_clipped` is the hard clip, for text that scrolls past an edge). Returns the end column.
pub fn put_str_fit(g: &mut Grid, col: u64, row: u64, max_cols: u64, s: &str, style: Style, cut: heme_ui_tokens::Cut) -> u64 {
tg_put_str_limit(g, col, row, Some(tg_sat_add(col, max_cols)), &heme_ui_tokens::fit_with(s, max_cols, cut, g.width_method), style)
}

/// Draws `s` starting at signed `(x, y)` (for negative scroll or slide-transition offsets).
pub fn put_str_signed(g: &mut Grid, x: i64, y: i64, s: &str, style: Style) -> i64 {
if y < 0 {
tg_sat_add_i64(x, heme_ui_tokens::str_width_with(s, g.width_method))
} else if x >= 0 {
let end: u64 = put_str(g, x as u64, y as u64, s, style);
end.min(i64::MAX as u64) as i64
} else {
let row: u64 = y as u64;
let cy0: u64 = g.clip.y as u64;
let cy1: u64 = cy0 + g.clip.h as u64;
let cx0: u64 = g.clip.x as u64;
let cx1: u64 = cx0 + g.clip.w as u64;
if row < cy0 || row >= cy1 || cx0 >= cx1 {
tg_sat_add_i64(x, heme_ui_tokens::str_width_with(s, g.width_method))
} else {
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
{
let (mut i, mut cur_x): (u64, i64) = (0, x);
loop {
if i >= s.len() as u64 {
break cur_x;
} else if cur_x >= 0 {
let end = tg_put_str_span(g, cur_x as u64, row, None, s, i, s.len() as u64, style);
break end.min(i64::MAX as u64) as i64;
} else {
let cl: Cluster = rt::text::cluster_at(s, i);
let (ni, nx) = {
let (mut p, mut px): (u64, i64) = (i, cur_x);
loop {
if p >= cl.end || px >= 0 {
break (p, px);
}
let (_ps, _pe, cw, next_p) = next_cluster_piece(s, p, cl.end, g.width_method);
let next_px: i64 = tg_sat_add_i64(px, cw);
if cw >= 2 && next_px > 0 {
let hi: u64 = (next_px as u64).min(cx1);
if cx0 < hi {
tg_blank_visible_span(g, cx0, hi, row, attr_bits, pb);
}
}
{
(p, px) = (next_p, next_px);
continue;
};
}
};
{
(i, cur_x) = (ni, nx);
continue;
};
}
}
}
}
}
}

/// Fills `r` (clipped to `g.clip`) with `ch` in `style`, preserving wide-glyph invariants at edges.
pub fn fill_rect(g: &mut Grid, r: heme_ui_tokens::Area, ch: u32, style: Style) {
let area = rect_intersect(g.clip, r);
let cw: u64 = heme_ui_tokens::scalar_width(ch as u64 as u32);
if !rect_empty(area) && cw > 0 {
let x0: u64 = area.x as u64;
let x1: u64 = area.x as u64 + area.w as u64;
let y0: u64 = area.y as u64;
let y1: u64 = area.y as u64 + area.h as u64;
if cw == 1 {
let gl: u32 = tg_scalar_glyph(g, ch as u64 as u32);
let new_a: u64 = heme_ui_tokens::cell_a(gl as u64, (style.attr.bits as u64) << ATTR_SHIFT, 1);
let new_b: u64 = pack_cell_b(style.fg, style.bg);
let span_len: u64 = area.w as u64;
for row in y0..y1 {
let base: u64 = row * g.cols;
let l_dirty: bool = tg_blank_wide_left(g, base, x0);
let r_dirty: bool = { let col = x1 - 1; let cols = g.cols; tg_blank_wide_right(g, base, col, cols) };
let span_dirty: bool = {
let na = &mut g.next_a[(base + x0) as usize..(base + x1) as usize];
let nb = &mut g.next_b[(base + x0) as usize..(base + x1) as usize];
if span_len <= na.len() as u64 && span_len <= nb.len() as u64 {
let mut diff: u64 = 0;
for i in 0..span_len {
diff = diff | (na[i as usize] ^ new_a) | (nb[i as usize] ^ new_b);
na[i as usize] = new_a;
nb[i as usize] = new_b;
}
diff != 0
} else {
false
}
};
if l_dirty || r_dirty || span_dirty {
mark_row_damaged(g, row);
}
}
} else {
for row in y0..y1 {
{
let mut col: u64 = x0;
loop {
if col + 1 < x1 {
put_char(g, col, row, ch, style);
{
col = col + 2;
continue;
};
} else {
if col < x1 {
put_char(g, col, row, rt::text::Char(32), style);
}
break;
}
}
}
}
}
}
}

pub fn clear_rect(g: &mut Grid, r: heme_ui_tokens::Area, style: Style) {
fill_rect(g, r, rt::text::Char(32), style);
}

pub(crate) fn tg_put_box_glyph(g: &mut Grid, col: u64, row: u64, scalar: u32, attr_bits: u64, pb: u64) {
if rect_contains(g.clip, col, row) {
tg_put_w1_in_clip(g, col, row, heme_ui_tokens::cell_a(scalar as u64, attr_bits, 1), pb);
}
}

pub fn hline(g: &mut Grid, col: u64, row: u64, len: u64, border: Border, style: Style) {
let gl: BorderGlyphs = border_glyphs(border);
fill_rect(g, rect(col, row, len, 1), rt::text::Char(gl.horizontal), style);
}

pub fn vline(g: &mut Grid, col: u64, row: u64, len: u64, border: Border, style: Style) {
let gl: BorderGlyphs = border_glyphs(border);
fill_rect(g, rect(col, row, 1, len), rt::text::Char(gl.vertical), style);
}

/// Draws a box border around `r` (`Single`, `Rounded`, `Double`, or `Thick`), clipped by `g.clip`.
pub fn draw_box(g: &mut Grid, r: heme_ui_tokens::Area, border: Border, style: Style) {
if r.w == 0 || r.h == 0 {} else if r.h == 1 {
hline(g, r.x as u64, r.y as u64, r.w as u64, border, style);
} else if r.w == 1 {
vline(g, r.x as u64, r.y as u64, r.h as u64, border, style);
} else {
let gl: BorderGlyphs = border_glyphs(border);
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
let x0: u64 = r.x as u64;
let x1: u64 = r.x as u64 + r.w as u64 - 1;
let y0: u64 = r.y as u64;
let y1: u64 = r.y as u64 + r.h as u64 - 1;
tg_put_box_glyph(g, x0, y0, gl.top_left, attr_bits, pb);
tg_put_box_glyph(g, x1, y0, gl.top_right, attr_bits, pb);
tg_put_box_glyph(g, x0, y1, gl.bottom_left, attr_bits, pb);
tg_put_box_glyph(g, x1, y1, gl.bottom_right, attr_bits, pb);
if r.w > 2 {
fill_rect(g, rect(x0 + 1, y0, r.w as u64 - 2, 1), rt::text::Char(gl.horizontal), style);
fill_rect(g, rect(x0 + 1, y1, r.w as u64 - 2, 1), rt::text::Char(gl.horizontal), style);
}
if r.h > 2 {
fill_rect(g, rect(x0, y0 + 1, 1, r.h as u64 - 2), rt::text::Char(gl.vertical), style);
fill_rect(g, rect(x1, y0 + 1, 1, r.h as u64 - 2), rt::text::Char(gl.vertical), style);
}
}
}

/// Draws a horizontal divider across `r` at `row` with `tee_left` and `tee_right` endcaps.
pub fn draw_divider_h(g: &mut Grid, r: heme_ui_tokens::Area, row: u64, border: Border, style: Style) {
if r.w > 0 && row >= r.y as u64 && row < r.y as u64 + r.h as u64 {
if r.w == 1 {
hline(g, r.x as u64, row, 1, border, style);
} else {
let gl: BorderGlyphs = border_glyphs(border);
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
tg_put_box_glyph(g, r.x as u64, row, gl.tee_left, attr_bits, pb);
tg_put_box_glyph(g, r.x as u64 + r.w as u64 - 1, row, gl.tee_right, attr_bits, pb);
if r.w > 2 {
fill_rect(g, rect(r.x as u64 + 1, row, r.w as u64 - 2, 1), rt::text::Char(gl.horizontal), style);
}
}
}
}

/// Draws a vertical divider across `r` at `col` with `tee_top` and `tee_bottom` endcaps.
pub fn draw_divider_v(g: &mut Grid, r: heme_ui_tokens::Area, col: u64, border: Border, style: Style) {
if r.h > 0 && col >= r.x as u64 && col < r.x as u64 + r.w as u64 {
if r.h == 1 {
vline(g, col, r.y as u64, 1, border, style);
} else {
let gl: BorderGlyphs = border_glyphs(border);
let attr_bits: u64 = (style.attr.bits as u64) << ATTR_SHIFT;
let pb: u64 = pack_cell_b(style.fg, style.bg);
tg_put_box_glyph(g, col, r.y as u64, gl.tee_top, attr_bits, pb);
tg_put_box_glyph(g, col, r.y as u64 + r.h as u64 - 1, gl.tee_bottom, attr_bits, pb);
if r.h > 2 {
fill_rect(g, rect(col, r.y as u64 + 1, 1, r.h as u64 - 2), rt::text::Char(gl.vertical), style);
}
}
}
}

// --- Bulk lane writes ---
// Writing cells in bulk: a picture that computes every cell itself (a dot canvas, a heat map, a
// video frame) hands over whole row spans of lane words instead of a `Style` a cell.
/// Blanks cell `idx` to a width-1 space while preserving its background color word.
pub(crate) fn tb_blank_keep_bg(g: &mut Grid, idx: u64) -> bool {
let oa: u64 = g.next_a[idx as usize];
let ob: u64 = g.next_b[idx as usize];
let nb: u64 = ob & BACKGROUND_MASK;
if oa != BLANK_A || ob != nb {
g.next_a[idx as usize] = BLANK_A;
g.next_b[idx as usize] = nb;
true
} else {
false
}
}

pub(crate) fn tb_normalize_put_span(g: &mut Grid, base: u64, end: u64, has_w3: bool, has_stale: bool, cut_right: bool) -> bool {
let mut fix: bool = false;
if has_w3 {
let mut k: u64 = base;
while k < end {
if unpack_width(g.next_a[k as usize]) == 3 {
if k > base && unpack_width(g.next_a[(k - 1) as usize]) == 2 {
if tb_blank_keep_bg(g, k - 1) {
fix = true;
}
}
if tb_blank_keep_bg(g, k) {
fix = true;
}
k += 1;
while k < end && unpack_width(g.next_a[k as usize]) == 0 {
if tb_blank_keep_bg(g, k) {
fix = true;
}
k += 1;
}
} else {
k += 1;
}
}
}
if unpack_width(g.next_a[base as usize]) == 0 {
if tb_blank_keep_bg(g, base) {
fix = true;
}
let mut k: u64 = base + 1;
while k < end && unpack_width(g.next_a[k as usize]) == 0 {
if tb_blank_keep_bg(g, k) {
fix = true;
}
k += 1;
}
}
let rw: u8 = unpack_width(g.next_a[(end - 1) as usize]);
if rw == 2 || (rw == 0 && cut_right) {
let mut k: u64 = end;
while k > base {
k = k - 1;
let kw: u8 = unpack_width(g.next_a[k as usize]);
if tb_blank_keep_bg(g, k) {
fix = true;
}
if kw != 0 {
break;
}
}
}
if has_stale {
let pn: u64 = pool_len(&g.pool);
for k in base..end {
let va: u64 = g.next_a[k as usize];
let gl: u32 = unpack_glyph(va);
if is_pooled_glyph(gl) && pooled_glyph_index(gl) as u64 >= pn {
{ let cols = g.cols; tg_sanitize_stale_cell(&mut g.next_a, &mut g.next_b, cols, k, va) };
fix = true;
}
}
}
fix
}

/// Writes the cells `a[i]`, `b[i]` to `row` from column `x0` on, as far as the row, the clip and
/// both slices go, and returns how many it wrote. `a` holds lane words from `pack_cell_a` (glyph,
/// attributes, width) and `b` from `pack_cell_b` (foreground, background). The row is marked
/// damaged only when a cell changed. The words are stored as given: a wide glyph is its head
/// (width 2) followed by a continuation (width 0) in the span. Wide glyphs split at either edge —
/// whether already in the row or clipped off the written span — and reserved `width == 3` sentinel
/// words (plus any immediately adjacent split head or trailing `width == 0` continuations) are
/// blanked while preserving their background word. Cells left of the clip are skipped from the
/// front of the slices, so `a[0]` always belongs at `x0`.
///
/// At `let diff: u64 = 0`: A 4-wide scan over slices checked once detects changes (switching to a
/// width-3-only scan once a change is seen) and tracks any `width == 3` sentinel bit; the lanes
/// are bulk-copied only when changed, staying within the budget in `bulk_tests.blood`.
pub fn put_lanes(g: &mut Grid, row: u64, x0: u64, a: &[u64], b: &[u64]) -> u64 {
let x: u64 = x0.max(g.clip.x as u64);
let skip: u64 = x - x0;
let src = (a.len() as u64).min(b.len() as u64);
let right: u64 = (g.clip.x as u64 + g.clip.w as u64).min(g.cols);
let w: u64 = if skip >= src || x >= right {
0
} else {
(src - skip).min(right - x)
};
if w == 0 || row < g.clip.y as u64 || row >= g.clip.y as u64 + g.clip.h as u64 || row >= g.rows {
0
} else {
let row_start: u64 = row * g.cols;
let base: u64 = row_start + x;
let end: u64 = base + w;
let head: bool = tg_blank_wide_left(g, row_start, x);
let tail: bool = { let col = x + w - 1; let cols = g.cols; tg_blank_wide_right(g, row_start, col, cols) };
let (raw_changed, has_w3, has_pool) = {
let na = slice_u64(&g.next_a, base, end);
let nb = slice_u64(&g.next_b, base, end);
let sa = &a[skip as usize..(skip + w) as usize];
let sb = &b[skip as usize..(skip + w) as usize];
if w <= na.len() as u64 && w <= nb.len() as u64 && w <= sa.len() as u64 && w <= sb.len() as u64 {
let mut diff: u64 = 0;
let mut w3: u64 = 0;
let mut pool: u64 = 0;
let whole: u64 = w & !3;
let mut i: u64 = 0;
while i < whole && diff == 0 {
let a0: u64 = sa[i as usize];
let a1: u64 = sa[(i + 1) as usize];
let a2: u64 = sa[(i + 2) as usize];
let a3: u64 = sa[(i + 3) as usize];
diff = (na[i as usize] ^ a0) | (nb[i as usize] ^ sb[i as usize]) | (na[(i + 1) as usize] ^ a1) | (nb[(i + 1) as usize] ^ sb[(i + 1) as usize]) | (na[(i + 2) as usize] ^ a2) | (nb[(i + 2) as usize] ^ sb[(i + 2) as usize]) | (na[(i + 3) as usize] ^ a3) | (nb[(i + 3) as usize] ^ sb[(i + 3) as usize]);
w3 = w3 | (a0 & (a0 >> 1)) | (a1 & (a1 >> 1)) | (a2 & (a2 >> 1)) | (a3 & (a3 >> 1));
pool = pool | a0 | a1 | a2 | a3;
i = i + 4;
}
while i < whole {
let a0: u64 = sa[i as usize];
let a1: u64 = sa[(i + 1) as usize];
let a2: u64 = sa[(i + 2) as usize];
let a3: u64 = sa[(i + 3) as usize];
w3 = w3 | (a0 & (a0 >> 1)) | (a1 & (a1 >> 1)) | (a2 & (a2 >> 1)) | (a3 & (a3 >> 1));
pool = pool | a0 | a1 | a2 | a3;
i = i + 4;
}
while i < w {
let va: u64 = sa[i as usize];
diff = diff | (na[i as usize] ^ va) | (nb[i as usize] ^ sb[i as usize]);
w3 = w3 | (va & (va >> 1));
pool = pool | va;
i += 1;
}
(diff != 0, (w3 & (1u64 << WIDTH_SHIFT)) != 0, (pool & GLYPH_POOL_BIT as u64) != 0)
} else {
(false, false, false)
}
};
let has_stale: bool = if has_pool {
let pn: u64 = pool_len(&g.pool);
let sa = &a[skip as usize..(skip + w) as usize];
'find_33: { for i in 0..w {
let gl: u32 = unpack_glyph(sa[i as usize]);
if is_pooled_glyph(gl) && pooled_glyph_index(gl) as u64 >= pn {
break 'find_33 true;
}
}
false
 }
} else {
false
};
let cut_right = skip + w < a.len() as u64 && unpack_width(a[(skip + w) as usize]) == 0;
let lw: u8 = unpack_width(a[skip as usize]);
let rw: u8 = unpack_width(a[(skip + w - 1) as usize]);
let needs_norm: bool = has_w3 || has_stale || lw == 0 || rw == 2 || (rw == 0 && cut_right);
let span_changed: bool = if needs_norm {
{
let orig_a = &mut rt::filled::<u64>(0, w)[..];
let orig_b = &mut rt::filled::<u64>(0, w)[..];
for i in 0..w {
orig_a[i as usize] = g.next_a[(base + i) as usize];
orig_b[i as usize] = g.next_b[(base + i) as usize];
}
if raw_changed {
rt::bytes::buf_copy(&mut g.next_a, base, a, skip, w);
rt::bytes::buf_copy(&mut g.next_b, base, b, skip, w);
}
let _ = tb_normalize_put_span(g, base, end, has_w3, has_stale, cut_right);
let mut diff_n: u64 = 0;
for i in 0..w {
diff_n = diff_n | (orig_a[i as usize] ^ g.next_a[(base + i) as usize]) | (orig_b[i as usize] ^ g.next_b[(base + i) as usize]);
}
diff_n != 0
}
} else {
if raw_changed {
rt::bytes::buf_copy(&mut g.next_a, base, a, skip, w);
rt::bytes::buf_copy(&mut g.next_b, base, b, skip, w);
}
raw_changed
};
if span_changed || head || tail {
mark_row_damaged(g, row);
}
w
}
}

#[inline]
pub(crate) fn blend_known_color(raw: u32, overlay: heme_ui_tokens::PackedColor, alpha: u8) -> Option<u32> {
let tag = raw >> 24;
let base = if tag == COLOR_TAG_RGB {
heme_ui_tokens::PackedColor::from_raw(raw)
} else if tag == COLOR_TAG_ANSI || tag == COLOR_TAG_PALETTE {
heme_ui_tokens::PackedColor::hex(cap_rgb(raw & 0xff))
} else {
return None;
};
Some(base.tint(overlay, alpha).raw())
}

#[inline]
pub(crate) fn blend_bg(raw_bg: u32, overlay: heme_ui_tokens::PackedColor, alpha: u8, blended_backdrop: u32) -> u32 {
if raw_bg == 0 {
blended_backdrop
} else {
blend_known_color(raw_bg, overlay, alpha).unwrap_or(raw_bg)
}
}

#[inline]
pub(crate) fn blend_cell_lanes(oa: u64, ob: u64, placeholder: bool, overlay: heme_ui_tokens::PackedColor, alpha: u8, blended_backdrop: u32) -> (u64, bool) {
if alpha == 255 {
let ov = overlay.raw() as u64;
let fg = if placeholder {
ob & 0xffff_ffff
} else {
ov
};
return (fg | (ov << 32), false);
}
if placeholder {
let nbg = blend_bg(unpack_bg_raw(ob), overlay, alpha, blended_backdrop);
return ((ob & 0xffff_ffff) | ((nbg as u64) << 32), false);
}
let rev_bit = (heme_ui_tokens::ATTR_REVERSE as u64) << ATTR_SHIFT;
if ob == 0 && (oa & rev_bit) != 0 {
return (0, true);
}
let raw_fg = unpack_fg_raw(ob);
let nfg = if raw_fg == 0 {
0
} else {
blend_known_color(raw_fg, overlay, alpha).unwrap_or(raw_fg)
};
let nbg = blend_bg(unpack_bg_raw(ob), overlay, alpha, blended_backdrop);
(nfg as u64 | ((nbg as u64) << 32), raw_fg == 0)
}

#[inline]
pub(crate) fn wide_span_end(g: &Grid, base: u64, c: u64, w: u8) -> u64 {
let mut span_end = c + 1;
if w == 2 {
while span_end < g.cols && unpack_width(g.next_a[(base + span_end) as usize]) == 0 {
span_end += 1;
}
}
span_end
}

/// Source-over alpha-blends `rgb24` (`0x00RRGGBB`) at `alpha` (`0..=255`) over `area`, clipped to
/// `g.clip` and the grid bounds, keeping existing glyphs intact (use `clear_rect` for an opaque
/// space fill). Both `rgb24` and `backdrop_rgb24` are packed `0x00RRGGBB` values (upper 8 bits are
/// masked off). `alpha == 0` is a no-op. For non-RGB cells with `alpha < 255`, ANSI and 256-color
/// palette entries resolve their low byte through the standard 256-color table (matching
/// `unpack_color` and the encoder) and blend to RGB; a canonical default foreground (`raw == 0`)
/// stays default and gains `ATTR_DIM` because the terminal's default foreground RGB is unknown,
/// including under `ATTR_REVERSE` where a default foreground renders as the background (when both
/// lanes are default under `ATTR_REVERSE`, both stay default with `ATTR_DIM`); otherwise a
/// canonical default background blends against `backdrop_rgb24`; any other non-RGB color tag stays
/// unchanged. At `alpha == 255`, both lanes become `rgb24` (as RGB) except placeholder
/// foregrounds. Wide glyphs straddling either clipped horizontal edge are skipped without mutating
/// cells outside the clipped region; enclosed wide glyphs share their blended color lane and
/// `ATTR_DIM` with trailing continuations. Valid width-1 Kitty Unicode placeholder cells
/// (`is_kitty_placeholder`) keep their foreground image ID and never gain `ATTR_DIM`.
pub fn blend_rect(g: &mut Grid, area: heme_ui_tokens::Area, rgb24: u32, alpha: u8, backdrop_rgb24: u32) {
if alpha == 0 || g.cols == 0 || g.rows == 0 {
return;
}
let vis = rect_intersect(rect_intersect(area, g.clip), rect(0, 0, g.cols, g.rows));
if rect_empty(vis) {
return;
}
let x0 = vis.x as u64;
let x1 = x0 + vis.w as u64;
let y0 = vis.y as u64;
let y1 = y0 + vis.h as u64;
let overlay = heme_ui_tokens::PackedColor::hex(rgb24);
let blended_backdrop = if alpha == 255 {
overlay.raw()
} else {
heme_ui_tokens::PackedColor::hex(backdrop_rgb24).tint(overlay, alpha).raw()
};
let dim_bit = (heme_ui_tokens::ATTR_DIM as u64) << ATTR_SHIFT;
let cols = g.cols;
for r in y0..y1 {
let base = r * cols;
let mut changed = false;
let mut c = x0;
while c < x1 {
let idx = base + c;
let oa = g.next_a[idx as usize];
let w = unpack_width(oa);
if w == 0 {
c += 1;
continue;
}
let span_end = wide_span_end(g, base, c, w);
if span_end > x1 {
c = span_end;
continue;
}
let ob = g.next_b[idx as usize];
let placeholder = is_kitty_placeholder(&g.pool, oa);
let (nb, add_dim) = blend_cell_lanes(oa, ob, placeholder, overlay, alpha, blended_backdrop);
for k in c..span_end {
let ki = base + k;
if g.next_b[ki as usize] != nb {
g.next_b[ki as usize] = nb;
changed = true;
}
if add_dim {
let ka = g.next_a[ki as usize];
let na = ka | dim_bit;
if na != ka {
g.next_a[ki as usize] = na;
changed = true;
}
}
}
c = span_end;
}
if changed {
mark_row_damaged(g, r);
}
}
}
