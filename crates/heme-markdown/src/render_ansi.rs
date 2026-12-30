//! `pkg/md/render_ansi.blood`.
use crate::*;

/// Minimum wrap column count when nesting blockquotes or lists from a wider terminal so deep
/// nesting (`> > > ...`) never explodes one line into thousands of tiny prefixed lines.
pub(crate) const MIN_NEST_WIDTH: u64 = 20;

#[inline]
pub(crate) fn ans_nest_width(width: u64, step: u64) -> u64 {
if width <= MIN_NEST_WIDTH {
width
} else if step >= width - MIN_NEST_WIDTH {
MIN_NEST_WIDTH
} else {
width - step
}
}

/// Active nesting depth of each inline ANSI SGR attribute, seeded from the enclosing block
/// (headings, table headers) so inner spans never clear an outer attribute or emit redundant
/// toggles. Leaving dim emits SGR 22 (which resets both dim and bold), so bold is restored
/// whenever an enclosing bold span remains active.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnsStyle {
pub(crate) bold: u64,
pub(crate) italic: u64,
pub(crate) underline: u64,
pub(crate) strike: u64,
}

#[inline(always)]
pub(crate) fn ans_enter(o: &mut Vec<u8>, depth: &mut u64, seq: &[u8]) {
if *depth == 0 {
o.extend_from_slice(seq);
}
*depth = (*depth).wrapping_add(1);
}

#[inline(always)]
pub(crate) fn ans_leave(o: &mut Vec<u8>, depth: &mut u64, seq: &[u8]) {
if *depth == 0 {
return;
}
*depth = (*depth).wrapping_sub(1);
if *depth == 0 {
o.extend_from_slice(seq);
}
}

#[inline(always)]
pub(crate) fn ans_leave_dim(o: &mut Vec<u8>, attrs: AnsStyle) {
if attrs.bold > 0 {
o.extend_from_slice(b"\x1b[22m\x1b[1m");
} else {
o.extend_from_slice(b"\x1b[22m");
}
}

/// Opens one emphasis tag's SGR attribute only when transitioning from inactive to active.
#[inline(always)]
pub(crate) fn ans_open(o: &mut Vec<u8>, tag: Tag, attrs: &mut AnsStyle) {
match tag {
Tag::Em => ans_enter(o, &mut attrs.italic, b"\x1b[3m"),
Tag::Strong => ans_enter(o, &mut attrs.bold, b"\x1b[1m"),
Tag::Del => ans_enter(o, &mut attrs.strike, b"\x1b[9m"),
}
}

#[inline(always)]
pub(crate) fn ans_stage_open(o: &mut Vec<u8>, buf: &mut [u8], bp: &mut u64, tag: Tag, a: &mut AnsStyle) {
match tag {
Tag::Em => {
if a.italic == 0 {
stage_put(o, buf, bp, b"\x1b[3m");
}
a.italic = a.italic.wrapping_add(1);
},
Tag::Strong => {
if a.bold == 0 {
stage_put(o, buf, bp, b"\x1b[1m");
}
a.bold = a.bold.wrapping_add(1);
},
Tag::Del => {
if a.strike == 0 {
stage_put(o, buf, bp, b"\x1b[9m");
}
a.strike = a.strike.wrapping_add(1);
},
}
}

#[inline(always)]
pub(crate) fn ans_stage_close(o: &mut Vec<u8>, buf: &mut [u8], bp: &mut u64, tag: Tag, a: &mut AnsStyle) {
match tag {
Tag::Em => if a.italic > 0 {
a.italic = a.italic.wrapping_sub(1);
if a.italic == 0 {
stage_put(o, buf, bp, b"\x1b[23m");
}
},
Tag::Strong => if a.bold > 0 {
a.bold = a.bold.wrapping_sub(1);
if a.bold == 0 {
stage_put(o, buf, bp, b"\x1b[22m");
}
},
Tag::Del => if a.strike > 0 {
a.strike = a.strike.wrapping_sub(1);
if a.strike == 0 {
stage_put(o, buf, bp, b"\x1b[29m");
}
},
}
}

/// Closes one emphasis tag's SGR attribute only when no outer span still holds it.
#[inline(always)]
pub(crate) fn ans_close(o: &mut Vec<u8>, tag: Tag, attrs: &mut AnsStyle) {
match tag {
Tag::Em => ans_leave(o, &mut attrs.italic, b"\x1b[23m"),
Tag::Strong => ans_leave(o, &mut attrs.bold, b"\x1b[22m"),
Tag::Del => ans_leave(o, &mut attrs.strike, b"\x1b[29m"),
}
}

/// First byte outside an ordinary ASCII run. The wrapper stops at spaces;
/// width and control filtering can pass them through with printable text.
#[inline]
pub(crate) fn ans_ascii_end(s: &[u8], from: u64, low: u8) -> u64 {
let mut at: u64 = from;
while (s.len() as u64).wrapping_sub(at) >= 32 {
let v = U8x32::load(s, at as usize);
let m: u64 = (v.lt(U8x32::splat(low)) | v.ge(U8x32::splat(127u8))).bitmask() as u64;
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if (s.len() as u64).wrapping_sub(at) >= 16 {
let v = U8x16::load(s, at as usize);
let m: u64 = (v.lt(U8x16::splat(low)) | v.ge(U8x16::splat(127u8))).bitmask() as u64;
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(16);
}
while at < s.len() as u64 && s[at as usize] >= low && s[at as usize] < 127 {
at = at.wrapping_add(1);
}
at
}

#[inline(always)]
pub(crate) fn ans_esc_end(bs: &[u8], at: u64) -> u64 {
if at.wrapping_add(2) < bs.len() as u64 && bs[at as usize] == 27 && bs[at.wrapping_add(1) as usize] == b'[' {
let mut j: u64 = at.wrapping_add(2);
let lim: u64 = (bs.len() as u64).min(at.wrapping_add(7));
while j < lim {
let c: u8 = bs[j as usize];
if c == b'm' {
return j.wrapping_add(1);
}
if c.wrapping_sub(48) > 11 {
break;
}
j = j.wrapping_add(1);
}
}
heme_ansi::sequence_end(bs, at)
}

#[inline]
pub(crate) fn ans_ctrl_at(bs: &[u8], from: u64, allow_nl: bool) -> u64 {
let n: u64 = bs.len() as u64;
let mut i: u64 = from;
while n.wrapping_sub(i) >= 32 {
let v = U8x32::load(bs, i as usize);
let c0 = v.lt(U8x32::splat(32u8)) & (!v.eq(U8x32::splat(9u8)));
let m: u64 = ((if allow_nl {
c0 & (!v.eq(U8x32::splat(10u8)))
} else {
c0
}) | v.eq(U8x32::splat(127u8)) | v.eq(U8x32::splat(0xc2u8)) | v.eq(U8x32::splat(0xd8u8)) | v.eq(U8x32::splat(0xe2u8))).bitmask() as u64;
if m != 0 {
return i.wrapping_add(m.trailing_zeros() as u64);
}
i = i.wrapping_add(32);
}
if n.wrapping_sub(i) >= 16 {
let v = U8x16::load(bs, i as usize);
let c0 = v.lt(U8x16::splat(32u8)) & (!v.eq(U8x16::splat(9u8)));
let m: u64 = ((if allow_nl {
c0 & (!v.eq(U8x16::splat(10u8)))
} else {
c0
}) | v.eq(U8x16::splat(127u8)) | v.eq(U8x16::splat(0xc2u8)) | v.eq(U8x16::splat(0xd8u8)) | v.eq(U8x16::splat(0xe2u8))).bitmask() as u64;
if m != 0 {
return i.wrapping_add(m.trailing_zeros() as u64);
}
i = i.wrapping_add(16);
}
while i < n {
let b: u8 = bs[i as usize];
if (b < 32 && b != 9 && !(allow_nl && b == 10)) || b == 127 || b == 0xc2 || b == 0xd8 || b == 0xe2 {
return i;
}
i = i.wrapping_add(1);
}
n
}

#[inline(always)]
pub(crate) fn ans_plain_scalar_width(cp: u32) -> u64 {
if (cp >= 0x00af && cp <= 0x02ff) || (cp >= 0x00a0 && cp <= 0x00ac && cp != 0x00a9) || (cp >= 0x0400 && cp <= 0x0482) || (cp >= 0x048a && cp <= 0x052f) || (cp >= 0x2010 && cp <= 0x2027) || (cp >= 0x2030 && cp <= 0x203b) || cp == 0x20ac {
1
} else if (cp >= 0x4e00 && cp <= 0x9fff) || (cp >= 0x3041 && cp <= 0x3096) || (cp >= 0x30a1 && cp <= 0x30fa) || (cp >= 0x3000 && cp <= 0x3029) || cp == 0x30fc || (cp >= 0xff01 && cp <= 0xff60) {
2
} else {
0
}
}

#[inline(always)]
pub(crate) fn ans_plain_scalar_at(bs: &[u8], at: u64) -> (u64, u64) {
let b0: u8 = bs[at as usize];
if b0 >= 0xc2 && b0 < 0xe0 && at.wrapping_add(1) < bs.len() as u64 && (bs[at.wrapping_add(1) as usize] & 0xc0) == 0x80 {
return (at.wrapping_add(2), ans_plain_scalar_width((((b0 & 31) as u32) << 6u32) | (bs[at.wrapping_add(1) as usize] & 63) as u32));
}
if b0 >= 0xe0 && b0 < 0xf0 && at.wrapping_add(2) < bs.len() as u64 && (bs[at.wrapping_add(1) as usize] & 0xc0) == 0x80 && (bs[at.wrapping_add(2) as usize] & 0xc0) == 0x80 {
let cp: u32 = (((b0 & 15) as u32) << 12u32) | (((bs[at.wrapping_add(1) as usize] & 63) as u32) << 6u32) | (bs[at.wrapping_add(2) as usize] & 63) as u32;
if cp >= 0x0800 {
return (at.wrapping_add(3), ans_plain_scalar_width(cp));
}
}
(at, 0)
}

#[inline(always)]
pub(crate) fn ans_nonjoining_at(bs: &[u8], at: u64) -> bool {
if at >= bs.len() as u64 || bs[at as usize] < 128 {
return true;
}
let (_, w) = ans_plain_scalar_at(bs, at);
w != 0
}

/// True when every byte in `s` is printable ASCII without inline specials (or GFM autolink
/// triggers when `gfm`), or (when `allow_nl`) a `\n` not preceded by ASCII whitespace.
#[inline(always)]
pub(crate) fn ans_is_plain_ascii(s: &[u8], gfm: bool, allow_nl: bool) -> bool {
ans_is_plain_ascii_ex(s, gfm, allow_nl, allow_nl)
}

pub(crate) fn ans_is_plain_ascii_ex(s: &[u8], gfm: bool, allow_nl: bool, check_nl_ws: bool) -> bool {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
if n >= 32 {
let lo = U8x32::from_array(if gfm {
PLAIN_GFM_LOW32
} else {
INLINE_LOW32
});
let hi = U8x32::from_array(if gfm {
PLAIN_GFM_HIGH32
} else {
INLINE_HIGH32
});
if !gfm && !check_nl_ws && allow_nl {
while i.wrapping_add(64) <= n {
let w0_: &[_; 64] = rt::window(s, i);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
if (((v0.lt(U8x32::splat(32u8)) | v0.ge(U8x32::splat(127u8)) | (!plain_nibble_vec32(v0, lo, hi).eq(U8x32::splat(0u8)))) & (!v0.eq(U8x32::splat(10u8)))) | ((v1.lt(U8x32::splat(32u8)) | v1.ge(U8x32::splat(127u8)) | (!plain_nibble_vec32(v1, lo, hi).eq(U8x32::splat(0u8)))) & (!v1.eq(U8x32::splat(10u8))))).any() {
return false;
}
i = i.wrapping_add(64);
}
}
while i.wrapping_add(32) <= n {
let v = U8x32::load(s, i as usize);
let is_nl = v.eq(U8x32::splat(10u8));
let raw_bad = v.lt(U8x32::splat(32u8)) | v.ge(U8x32::splat(127u8)) | (!plain_nibble_vec32(v, lo, hi).eq(U8x32::splat(0u8)));
if (if allow_nl {
raw_bad & !is_nl
} else {
raw_bad
}).any() {
return false;
}
if check_nl_ws {
let mut nlm: u64 = is_nl.bitmask() as u64;
while nlm != 0 {
let pos: u64 = i.wrapping_add(nlm.trailing_zeros() as u64);
nlm = nlm & nlm.wrapping_sub(1);
if pos > 0 && ascii_whitespace(s[pos.wrapping_sub(1) as usize]) {
return false;
}
}
}
if gfm {
let wm: u64 = v.eq(U8x32::splat(119u8)).bitmask() as u64;
if (wm & (wm >> 1u64)) != 0 || ((wm >> 31u64) != 0 && i.wrapping_add(32) < n && s[i.wrapping_add(32) as usize] == b'w') {
return false;
}
}
i = i.wrapping_add(32);
}
}
while i < n {
let b: u8 = s[i as usize];
if b < 32 {
if !allow_nl || b != 10 || (check_nl_ws && i > 0 && ascii_whitespace(s[i.wrapping_sub(1) as usize])) {
return false;
}
} else if b >= 127 || INLINE_LUT[b as u64 as usize] != 0 {
return false;
} else if gfm && (b == b':' || b == b'@' || (b == b'w' && i.wrapping_add(1) < n && s[i.wrapping_add(1) as usize] == b'w')) {
return false;
}
i = i.wrapping_add(1);
}
true
}

/// Advance by an ASCII run or a single grapheme. Keep the last ASCII
/// character with a following non-ASCII scalar: it could be its combining
/// mark or a variation selector. Neither run can contain a wrap point.
#[inline]
pub(crate) fn ans_advance(s: &str, at: u64, low: u8) -> Cluster {
assert!(at < s.len() as u64);
let bs = s.as_bytes();
if bs[at as usize] >= low && bs[at as usize] < 127 {
let mut end = ans_ascii_end(bs, at, low);
if end < bs.len() as u64 && !ans_nonjoining_at(bs, end) {
end -= 1;
}
if end > at {
return Cluster { end, width: end - at };
}
} else if bs[at as usize] >= 128 {
let (nx, w) = ans_plain_scalar_at(bs, at);
if w != 0 && ans_nonjoining_at(bs, nx) {
return Cluster { end: nx, width: w };
}
}
rt::text::cluster_at(s, at)
}

/// Flushes `bs[seg..i]` before a stripped control or end of slice, replacing a trailing incomplete
/// UTF-8 lead prefix (`0xC2`, `0xD8`, `0xE2`, or `0xE2 0x80`/`0xE2 0x81`) with U+FFFD so adjacent
/// bytes cannot join into a control sequence.
pub(crate) fn ans_flush_clean_seg(o: &mut Vec<u8>, bs: &[u8], seg: u64, i: u64) {
let b1: u8 = bs[(i - 1) as usize];
if b1 == 0xC2 || b1 == 0xD8 || b1 == 0xE2 {
if i - seg > 1 {
o.extend_from_slice(&bs[seg as usize..(i - 1) as usize]);
}
o.extend_from_slice(b"\xef\xbf\xbd");
} else if i - seg >= 2 && bs[(i - 2) as usize] == 0xE2 && (b1 == 0x80 || b1 == 0x81) {
if i - seg > 2 {
o.extend_from_slice(&bs[seg as usize..(i - 2) as usize]);
}
o.extend_from_slice(b"\xef\xbf\xbd");
} else {
o.extend_from_slice(&bs[seg as usize..i as usize]);
}
}

/// Appends `bs` with terminal control sequences stripped: C0 (below space, except tab), DEL, UTF-8
/// 8-bit C1 U+0080..U+009F (`0xC2 0x80..0x9F`, including C1 CSI and OSC), Unicode line and
/// paragraph separators (`U+2028..U+2029`, matching `pkg/terminal`), and Unicode bidi
/// override/isolate/mark controls (`U+061C`, `U+200E..U+200F`, `U+202A..U+202E`,
/// `U+2066..U+2069`). A document cannot move the cursor, inject escape sequences or line breaks,
/// or spoof text order.
pub(crate) fn ans_push_clean(o: &mut Vec<u8>, bs: &[u8]) {
let n: u64 = bs.len() as u64;
let mut seg: u64 = 0;
let mut i: u64 = 0;
while i < n {
let hit: u64 = ans_ctrl_at(bs, i, false);
if hit >= n {
break;
}
i = hit;
let b: u8 = bs[i as usize];
if b == 27 || b == 0xC2 {
let end = ans_esc_end(bs, i);
if end > i {
if i > seg {
ans_flush_clean_seg(o, bs, seg, i);
}
i = end;
seg = i;
continue;
}
}
if b == 0xD8 && i + 1 < n && bs[(i + 1) as usize] == 0x9C {
if i > seg {
ans_flush_clean_seg(o, bs, seg, i);
}
i = i + 2;
seg = i;
continue;
}
if b == 0xE2 && i + 2 < n {
let b1: u8 = bs[(i + 1) as usize];
let b2: u8 = bs[(i + 2) as usize];
let is_line_sep: bool = b1 == 0x80 && (b2 == 0xA8 || b2 == 0xA9);
let is_bidi: bool = (b1 == 0x80 && (b2 == 0x8E || b2 == 0x8F || (b2 >= 0xAA && b2 <= 0xAE))) || (b1 == 0x81 && b2 >= 0xA6 && b2 <= 0xA9);
if is_line_sep || is_bidi {
if i > seg {
ans_flush_clean_seg(o, bs, seg, i);
}
i = i + 3;
seg = i;
continue;
}
}
if (b < b' ' && b != b'\t') || b == 127 {
if i > seg {
ans_flush_clean_seg(o, bs, seg, i);
}
seg = i + 1;
}
i = i + 1;
}
if seg < n {
ans_flush_clean_seg(o, bs, seg, n);
}
}

pub(crate) fn ans_clean_str(bs: &[u8]) -> Str {
let mut o: Vec<u8> = Vec::with_capacity(bs.len());
ans_push_clean(&mut o, bs);
rt::vec_::into_str_lossy(o)
}

/// One grapheme cluster and its terminal cell width (UAX #29 + UAX #11 + UTS #51), with a fast
/// path for standalone printable ASCII.
pub(crate) fn ans_next_cluster(s: &str, i: u64) -> Cluster {
assert!(i < s.len() as u64);
let b: u8 = s.as_bytes()[i as usize];
if b >= 32 && b < 127 && (i + 1 >= s.len() as u64 || s.as_bytes()[(i + 1) as usize] < 128) {
Cluster { end: i + 1, width: 1 }
} else {
rt::text::cluster_at(s, i)
}
}

/// Visible terminal columns in `s`: escapes count 0; CJK/emoji/ZWJ/combining marks use Unicode
/// grapheme display widths from `std.text`.
pub(crate) fn ans_width(s: &str) -> u64 {
let mut n: u64 = 0;
let mut i: u64 = 0;
while i < s.len() as u64 {
let b: u8 = s.as_bytes()[i as usize];
if b == 27 || b == 0xC2 {
let end = heme_ansi::sequence_end(s.as_bytes(), i);
if end > i {
i = end;
continue;
}
}
let c = ans_advance(s, i, 32);
n = n + c.width;
i = c.end;
}
n
}

pub(crate) fn ans_width_bytes(bs: &[u8]) -> u64 {
let len: u64 = bs.len() as u64;
let mut w: u64 = 0;
let mut i: u64 = 0;
while i < len {
let b: u8 = bs[i as usize];
if b >= 32 && b < 127 {
let end = ans_ascii_end(bs, i, 32);
if end < len && !ans_nonjoining_at(bs, end) {
return w + ans_width(&rt::text::from_utf8_lossy(&bs[i as usize..len as usize]));
}
w += end - i;
i = end;
} else if b == 27 {
let end = ans_esc_end(bs, i);
if end > i {
i = end;
} else {
return ans_width(&rt::text::from_utf8_lossy(bs));
}
} else if b >= 128 {
let (nx, cw) = ans_plain_scalar_at(bs, i);
if cw != 0 && ans_nonjoining_at(bs, nx) {
w += cw;
i = nx;
} else {
return w + ans_width(&rt::text::from_utf8_lossy(&bs[i as usize..len as usize]));
}
} else {
return ans_width(&rt::text::from_utf8_lossy(bs));
}
}
w
}

pub(crate) fn ans_fit_bytes(bs: &[u8], width: u64) -> (u64, u64) {
let mut i: u64 = 0;
let mut n: u64 = 0;
while i < bs.len() as u64 {
let b: u8 = bs[i as usize];
if b == 27 {
let se = ans_esc_end(bs, i);
if se > i {
i = se;
continue;
}
return (INL_NONE, 0);
}
if b >= 32 && b < 127 {
let mut ae = ans_ascii_end(bs, i, 32);
if ae < bs.len() as u64 && !ans_nonjoining_at(bs, ae) {
ae = ae.wrapping_sub(1);
if ae == i {
return (INL_NONE, 0);
}
}
let take = ae.wrapping_sub(i).min(width.wrapping_sub(n));
i = i.wrapping_add(take);
n = n.wrapping_add(take);
if n == width && i < ae {
break;
}
continue;
}
if b >= 128 {
let (nx, cw) = ans_plain_scalar_at(bs, i);
if cw != 0 && ans_nonjoining_at(bs, nx) {
if n.wrapping_add(cw) > width {
break;
}
n = n.wrapping_add(cw);
i = nx;
continue;
}
}
return (INL_NONE, 0);
}
(i, n)
}

/// Byte end and visible column width of the longest grapheme-aligned prefix of `s` within
/// `width` columns.
pub(crate) fn ans_fit_prefix(s: &str, width: u64) -> (u64, u64) {
let (fi, fn_) = ans_fit_bytes(s.as_bytes(), width);
if fi != INL_NONE {
return (fi, fn_);
}
let mut n: u64 = 0;
let mut i: u64 = 0;
while i < s.len() as u64 {
let end = heme_ansi::sequence_end(s.as_bytes(), i);
if end > i {
i = end;
continue;
}
let c: Cluster = ans_next_cluster(s, i);
if n + c.width > width {
break;
}
n += c.width;
i = c.end;
}
(i, n)
}

#[inline(always)]
pub(crate) fn ans_wrap_vec(bs: &[u8], bad: u64, sp: u64, step: u64, i: &mut u64, col: &mut u64, space_at: &mut u64, space_col: &mut u64, have_space: &mut bool) -> u64 {
if bad == 0 {
if sp != 0 {
let last = 63u64.wrapping_sub(sp.leading_zeros() as u64);
*space_at = (*i).wrapping_add(last);
*space_col = (*col).wrapping_add(last);
*have_space = true;
}
*col = (*col).wrapping_add(step);
*i = (*i).wrapping_add(step);
return 1;
}
let tz: u64 = bad.trailing_zeros() as u64;
let spm: u64 = sp & 1u64.wrapping_shl(tz as u32).wrapping_sub(1);
if spm != 0 {
let last = 63u64.wrapping_sub(spm.leading_zeros() as u64);
*space_at = (*i).wrapping_add(last);
*space_col = (*col).wrapping_add(last);
*have_space = true;
}
*col = (*col).wrapping_add(tz);
*i = (*i).wrapping_add(tz);
let b: u8 = bs[*i as usize];
if b == 10 {
*col = 0;
*have_space = false;
*i = (*i).wrapping_add(1);
return 1;
}
if b == 27 {
let end = ans_esc_end(bs, *i);
if end > *i {
*i = end;
return 1;
}
}
0
}

/// Word-wraps pure ASCII + ESC-CSI `bs` into `out` with 32-byte SIMD fast-advance; when `has_pfx`
/// is true, writes `lead`/`cont` prefixes and trailing newlines directly into `out` (bailing on
/// embedded `\n` or empty wrapped segments so the caller falls back cleanly without mutating `ctx`).
/// All indices stay within `0..=bs.len`; `space_col < col` whenever `have_space && space_col > 0`.
#[inline(always)]
pub(crate) fn ans_wrap_ascii_core(out: &mut Vec<u8>, bs: &[u8], width: u64, lead: &[u8], cont: &[u8], at_first_in: bool, has_pfx: bool) -> bool {
let n: u64 = bs.len() as u64;
let mark: u64 = out.len() as u64;
let mut seg: u64 = 0;
let mut col: u64 = 0;
let mut space_at: u64 = 0;
let mut space_col: u64 = 0;
let mut have_space: bool = false;
let mut i: u64 = 0;
let mut at_first: bool = at_first_in;
buf_reserve(out, if has_pfx {
n.wrapping_add(lead.len() as u64).wrapping_add((cont.len() as u64).wrapping_mul(4)).wrapping_add(8)
} else {
n
});
while i < n {
if col.wrapping_add(32) <= width && n.wrapping_sub(i) >= 32 {
let v = U8x32::load(bs, i as usize);
let bad: u64 = (v.lt(U8x32::splat(32u8)) | v.ge(U8x32::splat(127u8))).bitmask() as u64;
if !(has_pfx && bad != 0 && bs[i.wrapping_add(bad.trailing_zeros() as u64) as usize] == 10) && ans_wrap_vec(bs, bad, v.eq(U8x32::splat(32u8)).bitmask() as u64, 32, &mut i, &mut col, &mut space_at, &mut space_col, &mut have_space) != 0 {
continue;
}
out.truncate(mark as usize);
return false;
}
if col.wrapping_add(16) <= width && n.wrapping_sub(i) >= 16 {
let v = U8x16::load(bs, i as usize);
let bad: u64 = (v.lt(U8x16::splat(32u8)) | v.ge(U8x16::splat(127u8))).bitmask() as u64;
if !(has_pfx && bad != 0 && bs[i.wrapping_add(bad.trailing_zeros() as u64) as usize] == 10) && ans_wrap_vec(bs, bad, v.eq(U8x16::splat(32u8)).bitmask() as u64, 16, &mut i, &mut col, &mut space_at, &mut space_col, &mut have_space) != 0 {
continue;
}
out.truncate(mark as usize);
return false;
}
let b: u8 = bs[i as usize];
if b >= 33 && b < 127 {
let j: u64 = ans_ascii_end(bs, i, 33);
if j < n && bs[j as usize] >= 128 {
out.truncate(mark as usize);
return false;
}
let cw: u64 = j.wrapping_sub(i);
if col.wrapping_add(cw) > width && have_space && space_col > 0 {
if has_pfx {
if space_at == seg {
out.truncate(mark as usize);
return false;
}
if at_first {
if !lead.is_empty() {
out.extend_from_slice(lead);
}
at_first = false;
} else if !cont.is_empty() {
out.extend_from_slice(cont);
}
}
out.extend_from_slice(&bs[seg as usize..space_at as usize]);
out.push(10);
seg = space_at.wrapping_add(1);
col = col.wrapping_sub(space_col).wrapping_sub(1);
have_space = false;
}
col = col.wrapping_add(cw);
i = j;
} else if b == 32 {
space_at = i;
space_col = col;
have_space = true;
col = col.wrapping_add(1);
i = i.wrapping_add(1);
} else if b == 10 && !has_pfx {
col = 0;
have_space = false;
i = i.wrapping_add(1);
} else if b == 27 {
let end = ans_esc_end(bs, i);
if end > i {
i = end;
} else {
out.truncate(mark as usize);
return false;
}
} else {
out.truncate(mark as usize);
return false;
}
}
if has_pfx {
if seg >= n {
out.truncate(mark as usize);
return false;
}
if at_first {
if !lead.is_empty() {
out.extend_from_slice(lead);
}
} else if !cont.is_empty() {
out.extend_from_slice(cont);
}
out.extend_from_slice(&bs[seg as usize..n as usize]);
out.push(10);
} else if seg < n {
out.extend_from_slice(&bs[seg as usize..n as usize]);
}
true
}

pub(crate) fn ans_wrap_ascii_into(out: &mut Vec<u8>, bs: &[u8], width: u64) -> bool {
ans_wrap_ascii_core(out, bs, width, b"", b"", false, false)
}

pub(crate) fn ans_wrap_ascii_pfx(out: &mut Vec<u8>, bs: &[u8], width: u64, ctx: &mut AnsCtx) -> bool {
if !ans_wrap_ascii_core(out, bs, width, &ctx.lead, &ctx.cont, ctx.at_first, true) {
return false;
}
if ctx.at_first {
ctx.lead.clear();
ctx.lead_qdim = false;
ctx.at_first = false;
}
true
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WrapKind {
Narrow,
Wide,
}

/// Line-wrapping cursor shared by the fast UTF-8 loop and the grapheme-cluster tail.
/// When `wide_col > 0`, `wide_at` is the retained break right after the last wide grapheme.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnsWrapState {
pub(crate) seg: u64,
pub(crate) col: u64,
pub(crate) space_at: u64,
pub(crate) space_col: u64,
pub(crate) have_space: bool,
pub(crate) wide_at: u64,
pub(crate) wide_col: u64,
}

/// Break before `bs[tok.start..tok.end]` when adding `cw` visible cells would exceed `width`.
/// Prefers the last ASCII space, then breaks before a wide grapheme or after the last wide one.
#[inline(always)]
pub(crate) fn ans_wrap_break(out: &mut Vec<u8>, bs: &[u8], width: u64, tok: Span, cw: u64, kind: WrapKind, st: &mut AnsWrapState) {
if cw == 0 {
return;
}
if st.wide_col > 0 && st.wide_col == st.col {
st.wide_at = tok.start;
}
if st.col + cw > width && st.have_space && st.space_col > 0 {
out.extend_from_slice(&bs[st.seg as usize..st.space_at as usize]);
out.push(b'\n');
let shift = st.space_col + 1;
st.seg = st.space_at + 1;
st.col -= shift;
st.have_space = false;
st.wide_col = if st.wide_col > shift {
st.wide_col - shift
} else {
0
};
}
if st.col + cw > width && st.col > 0 {
if matches!(kind, WrapKind::Wide) {
out.extend_from_slice(&bs[st.seg as usize..tok.start as usize]);
out.push(b'\n');
st.seg = tok.start;
st.col = 0;
st.have_space = false;
st.wide_col = 0;
} else if st.wide_col > 0 {
out.extend_from_slice(&bs[st.seg as usize..st.wide_at as usize]);
out.push(b'\n');
st.seg = st.wide_at;
st.col -= st.wide_col;
st.have_space = false;
st.wide_col = 0;
}
}
st.col += cw;
if matches!(kind, WrapKind::Wide) {
st.wide_at = tok.end;
st.wide_col = st.col;
}
}

/// Record an ASCII space or newline on the wrapping cursor.
#[inline(always)]
pub(crate) fn ans_wrap_sep(st: &mut AnsWrapState, b: u8, i: u64) {
if b == 32 {
st.space_at = i;
st.space_col = st.col;
st.have_space = true;
st.col = st.col.wrapping_add(1);
} else {
st.col = 0;
st.have_space = false;
}
st.wide_col = 0;
}

#[cold]
pub(crate) fn ans_wrap_slow_tail(out: &mut Vec<u8>, s: &str, width: u64, st: &mut AnsWrapState, i: &mut u64) {
let bs = s.as_bytes();
while *i < s.len() as u64 {
let b = s.as_bytes()[*i as usize];
if b == 27 || b == 0xC2 {
let end = heme_ansi::sequence_end(s.as_bytes(), *i);
if end > *i {
*i = end;
continue;
}
}
if b == 32 || b == 10 {
ans_wrap_sep(st, b, *i);
*i += 1;
continue;
}
let c = ans_advance(s, *i, 33);
let kind: WrapKind = if c.width >= 2 && (b >= 128 || c.end - *i != c.width) {
WrapKind::Wide
} else {
WrapKind::Narrow
};
ans_wrap_break(out, bs, width, Span { start: *i, end: c.end }, c.width, kind, st);
*i = c.end;
}
if st.seg < bs.len() as u64 {
out.extend_from_slice(&bs[st.seg as usize..bs.len()]);
}
}

pub(crate) fn ans_wrap_bytes_into(out: &mut Vec<u8>, bs: &[u8], width: u64) {
let n: u64 = bs.len() as u64;
buf_reserve(out, n);
let mut st = AnsWrapState { seg: 0, col: 0, space_at: 0, space_col: 0, have_space: false, wide_at: 0, wide_col: 0 };
let mut i: u64 = 0;
let mut pk_at: u64 = INL_NONE;
let mut pk_end: u64 = 0;
let mut pk_w: u64 = 0;
while i < n {
let b: u8 = bs[i as usize];
let mut nx: u64 = 0;
let mut cw: u64 = 0;
if b >= 128 {
if b == 0xc2 && i.wrapping_add(1) < n && bs[i.wrapping_add(1) as usize] >= 0x80 && bs[i.wrapping_add(1) as usize] < 0xa0 {
break;
}
if pk_at == i {
nx = pk_end;
cw = pk_w;
} else {
let (e, w) = ans_plain_scalar_at(bs, i);
nx = e;
cw = w;
}
if cw == 0 {
break;
}
if nx < n && bs[nx as usize] >= 128 {
let (e2, w2) = ans_plain_scalar_at(bs, nx);
if w2 == 0 {
break;
}
pk_at = nx;
pk_end = e2;
pk_w = w2;
}
} else if b >= 33 && b < 127 {
nx = ans_ascii_end(bs, i, 33);
if nx < n && bs[nx as usize] >= 128 {
let (e2, w2) = ans_plain_scalar_at(bs, nx);
if w2 == 0 {
nx = nx.wrapping_sub(1);
if nx == i {
break;
}
} else {
pk_at = nx;
pk_end = e2;
pk_w = w2;
}
}
cw = nx.wrapping_sub(i);
} else if b == 32 || b == 10 {
ans_wrap_sep(&mut st, b, i);
i = i.wrapping_add(1);
continue;
} else if b == 27 {
let end = ans_esc_end(bs, i);
if end > i {
let mut j: u64 = i.wrapping_add(1);
while j < end && bs[j as usize] < 128 {
j = j.wrapping_add(1);
}
if j == end {
i = end;
continue;
}
}
break;
} else {
break;
}
let kind: WrapKind = if b >= 128 && cw >= 2 {
WrapKind::Wide
} else {
WrapKind::Narrow
};
ans_wrap_break(out, bs, width, Span { start: i, end: nx }, cw, kind, &mut st);
i = nx;
}
if i < n {
ans_wrap_slow_tail(out, &rt::text::from_utf8_lossy(bs), width, &mut st, &mut i);
return;
}
if st.seg < n {
out.extend_from_slice(&bs[st.seg as usize..n as usize]);
}
}

#[inline(always)]
pub(crate) fn ans_emit_rendered(o: &mut Vec<u8>, bs: &[u8], width: u64, open_sgr: &str, close_sgr: &str, ctx: &mut AnsCtx, wrap_buf: &mut Vec<u8>) {
if !ans_has_prefix(ctx) {
if !open_sgr.is_empty() {
rt::push_bytes(o, open_sgr.as_bytes());
}
if width == 0 || (bs.len() as u64) <= width {
o.extend_from_slice(bs);
} else if !ans_wrap_ascii_into(o, bs, width) {
ans_wrap_bytes_into(o, bs, width);
}
if !close_sgr.is_empty() {
rt::push_bytes(o, close_sgr.as_bytes());
}
o.push(10);
ctx.at_first = false;
} else if width == 0 || (bs.len() as u64) <= width {
ans_emit_block_text(o, bs, open_sgr, close_sgr, ctx);
} else if open_sgr.is_empty() && close_sgr.is_empty() && ctx.quote_bars == 0 && ans_wrap_ascii_pfx(o, bs, width, ctx) {} else {
wrap_buf.clear();
if !ans_wrap_ascii_into(wrap_buf, bs, width) {
ans_wrap_bytes_into(wrap_buf, bs, width);
}
ans_emit_block_text(o, wrap_buf, open_sgr, close_sgr, ctx);
}
}

pub(crate) fn ans_emit_inline(o: &mut Vec<u8>, sb: &[u8], width: u64, open_sgr: &str, close_sgr: &str, outer: AnsStyle, ctx: &mut AnsCtx, sc: &mut Inlines) {
if ans_is_plain_ascii(sb, matches!(sc.inl.flavor, Flavor::Gfm), true) {
ans_emit_rendered(o, sb, width, open_sgr, close_sgr, ctx, &mut sc.cell_unesc);
return;
}
sc.cell_buf.clear();
ans_inline_b(&mut sc.cell_buf, sb, &mut sc.inl, outer);
ans_emit_rendered(o, &sc.cell_buf, width, open_sgr, close_sgr, ctx, &mut sc.cell_unesc);
}

pub(crate) fn ans_inline_b(o: &mut Vec<u8>, sb: &[u8], sc: &mut InlScratch, outer: AnsStyle) {
if sb.is_empty() {
return;
}
if !inl_parse_into(sb, sc) {
ans_push_clean(o, sb);
return;
}
let mut attrs: AnsStyle = outer;
let mut image: Option<u64> = None;
let mut anchor: Option<u64> = None;
let delims = &sc.delims[..];
let tags = &sc.tags[..];
let mut cfront: u64 = 0;
let mut buf: [u8; 256] = [0u8; 256];
let mut bp: u64 = 0;
for &t in sc.toks.iter() {
if let Some(id) = image {
stage_flush(o, &buf, &mut bp);
if let Tok::Close(slot) = t && slot == id {
o.push(b']');
ans_leave_dim(o, attrs);
image = None;
} else {
emit_alt_token(o, sb, sc, t, RenderMode::Ansi);
}
continue;
}
match t {
Tok::TextSrc { st, en } => {
if st >= cfront {
cfront = ans_ctrl_at(sb, st, false);
}
if en <= cfront {
stage_put(o, &mut buf, &mut bp, &sb[st as usize..en as usize]);
} else {
stage_flush(o, &buf, &mut bp);
ans_push_clean(o, &sb[st as usize..en as usize]);
}
},
Tok::TextPool { st, en } => {
stage_flush(o, &buf, &mut bp);
ans_push_clean(o, &sc.pool[st as usize..en as usize]);
},
Tok::Code { st, en } => {
if st >= cfront {
cfront = ans_ctrl_at(sb, st, false);
}
if en <= cfront {
let (a, b) = code_span_bounds(&sb[st as usize..en as usize]);
let blen: u64 = b - a;
if blen <= 128 {
if bp + blen + 10 > 256 {
stage_flush(o, &buf, &mut bp);
}
stage_copy32(&mut buf, bp, b"\x1b[36m");
stage_copy(&mut buf, bp + 5, &sb[(st + a) as usize..(st + b) as usize]);
stage_copy32(&mut buf, bp + 5 + blen, b"\x1b[39m");
bp += 10 + blen;
} else {
stage_flush(o, &buf, &mut bp);
o.extend_from_slice(b"\x1b[36m");
o.extend_from_slice(&sb[(st + a) as usize..(st + b) as usize]);
o.extend_from_slice(b"\x1b[39m");
}
} else {
stage_flush(o, &buf, &mut bp);
rt::push_bytes(o, "\x1b[36m".as_bytes());
emit_code_span(o, &sb[st as usize..en as usize], RenderMode::Ansi);
rt::push_bytes(o, "\x1b[39m".as_bytes());
}
},
Tok::Html { st, en } => {
stage_flush(o, &buf, &mut bp);
ans_push_clean(o, &sb[st as usize..en as usize]);
},
Tok::AutoUri { st, en } | Tok::AutoUriPool { st, en } | Tok::AutoEmail { st, en } | Tok::AutoEmailPool { st, en } | Tok::AutoAddr { st, en } | Tok::AutoAddrPool { st, en } | Tok::AutoWww { st, en } => {
let url = if matches!(t, Tok::AutoUriPool { .. } | Tok::AutoEmailPool { .. } | Tok::AutoAddrPool { .. }) {
&sc.pool[st as usize..en as usize]
} else {
&sb[st as usize..en as usize]
};
stage_flush(o, &buf, &mut bp);
ans_enter(o, &mut attrs.underline, b"\x1b[4m");
ans_push_clean(o, url);
ans_leave(o, &mut attrs.underline, b"\x1b[24m");
},
Tok::Open(slot) => {
let link = sc.links[slot as usize];
if matches!(link.kind, BracketKind::Image) {
stage_flush(o, &buf, &mut bp);
image = Some(slot);
rt::push_bytes(o, "\x1b[2m[image: ".as_bytes());
} else if link.target.safe {
if attrs.underline == 0 {
stage_put(o, &mut buf, &mut bp, b"\x1b[4m");
}
attrs.underline += 1;
anchor = Some(o.len() as u64 + bp);
}
},
Tok::Close(slot) => {
if let Some(start) = anchor {
let tgt = sc.links[slot as usize].target;
let raw_url = link_dest(sb, sc, tgt);
let is_clean = tgt.url_safe || (ans_ctrl_at(raw_url, 0, false) == raw_url.len() as u64 && rt::bytes::is_valid_utf8(raw_url));
let clean_owned: Str = if is_clean {
Str::new()
} else {
ans_clean_str(raw_url)
};
let url = if is_clean {
raw_url
} else {
clean_owned.as_bytes()
};
let olen = o.len() as u64;
let show: bool = !url.is_empty() && url[0] != b'#' && (if start >= olen {
!rt::bytes::eq(&buf[(start - olen) as usize..bp as usize], url)
} else {
stage_flush(o, &buf, &mut bp);
!rt::bytes::eq(&o[start as usize..], url)
});
let close_ul: bool = attrs.underline == 1;
if attrs.underline > 0 {
attrs.underline -= 1;
}
if show && url.len() <= 192 {
let dim_len: u64 = if attrs.bold > 0 {
9
} else {
5
};
let need: u64 = (if close_ul {
5
} else {
0
}) + 5 + url.len() as u64 + dim_len;
if bp + need > 256 {
stage_flush(o, &buf, &mut bp);
}
if close_ul {
stage_copy32(&mut buf, bp, b"\x1b[24m");
bp += 5;
}
stage_copy32(&mut buf, bp, b" \x1b[2m");
bp += 5;
stage_copy(&mut buf, bp, url);
bp += url.len() as u64;
if attrs.bold > 0 {
stage_copy32(&mut buf, bp, b"\x1b[22m\x1b[1m");
} else {
stage_copy32(&mut buf, bp, b"\x1b[22m");
}
bp += dim_len;
} else {
if close_ul {
stage_put(o, &mut buf, &mut bp, b"\x1b[24m");
}
if show {
stage_flush(o, &buf, &mut bp);
o.extend_from_slice(b" \x1b[2m");
o.extend_from_slice(url);
ans_leave_dim(o, attrs);
}
}
anchor = None;
}
},
Tok::Break(..) => {
if bp < 256 {
buf[bp as usize] = 10;
bp += 1;
} else {
stage_flush(o, &buf, &mut bp);
o.push(b'\n');
}
},
Tok::Delim(slot) => {
let d = delims[slot as usize];
if d.literal == 0 && d.closes_head >= TAG_INLINE_EM && d.opens_head >= TAG_INLINE_EM {
if d.closes_head != INL_NONE {
ans_stage_close(o, &mut buf, &mut bp, inline_to_tag(d.closes_head), &mut attrs);
}
if d.opens_head != INL_NONE {
ans_stage_open(o, &mut buf, &mut bp, inline_to_tag(d.opens_head), &mut attrs);
}
} else {
stage_flush(o, &buf, &mut bp);
emit_delim_tags(o, delims, slot, tags, &mut attrs);
}
},
}
}
stage_flush(o, &buf, &mut bp);
}

/// Streaming line-prefix state threaded through nested blockquotes and lists so output is written
/// directly into the final `Vec<u8>` in one pass (no per-depth scratch buffer copies) and
/// consecutive quote bars share one `\x1b[2m...\x1b[22m` dim span. `lead` is valid only while
/// `at_first` is `true` and is cleared on first consumption.
#[derive(Clone, Debug)]
pub(crate) struct AnsCtx {
pub(crate) lead: Bytes,
pub(crate) cont: Bytes,
pub(crate) at_first: bool,
pub(crate) in_list: bool,
pub(crate) lead_qdim: bool,
pub(crate) cont_qdim: bool,
pub(crate) quote_bars: u64,
}

pub(crate) fn ans_ctx_new() -> AnsCtx {
AnsCtx { lead: Bytes::new(), cont: Bytes::new(), at_first: true, in_list: false, lead_qdim: false, cont_qdim: false, quote_bars: 0 }
}

#[inline]
pub(crate) fn ans_has_prefix(ctx: &AnsCtx) -> bool {
(ctx.at_first && !ctx.lead.is_empty()) || !ctx.cont.is_empty()
}

#[inline]
pub(crate) fn ans_write_line_pfx(o: &mut Vec<u8>, ctx: &mut AnsCtx) {
if ctx.at_first {
if !ctx.lead.is_empty() {
o.extend_from_slice(&ctx.lead);
ctx.lead.clear();
}
ctx.lead_qdim = false;
ctx.at_first = false;
} else if !ctx.cont.is_empty() {
o.extend_from_slice(&ctx.cont);
}
}

#[inline]
pub(crate) fn ans_push_qbar(buf: &mut Bytes, qdim: &mut bool) {
if *qdim && buf.len() >= 5 {
buf.truncate(buf.len() - 5);
rt::push_bytes(buf, "│ \x1b[22m".as_bytes());
} else {
rt::push_bytes(buf, "\x1b[2m│ \x1b[22m".as_bytes());
*qdim = true;
}
}

#[inline]
pub(crate) fn ans_pop_qbar(buf: &mut Bytes, prev_len: u64, prev_qdim: bool) {
if prev_qdim && prev_len >= 5 {
buf.truncate((prev_len - 5) as usize);
rt::push_bytes(buf, "\x1b[22m".as_bytes());
} else {
buf.truncate(prev_len as usize);
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnsIntensity {
pub(crate) bold: bool,
pub(crate) dim: bool,
}

pub(crate) fn ans_apply_sgr_intensity(st: &mut AnsIntensity, code: u64) {
match code {
0 => { *st = AnsIntensity { bold: false, dim: false }; },
1 => { st.bold = true; },
2 => { st.dim = true; },
22 => { *st = AnsIntensity { bold: false, dim: false }; },
_ => {},
}
}

/// Advances `st` across SGR intensity codes (`0`, `1`, `2`, `22`) in `seg`; untrusted input
/// escapes were already stripped before rendering.
pub(crate) fn ans_scan_intensity(seg: &[u8], st: &mut AnsIntensity) {
let n: u64 = seg.len() as u64;
let mut i: u64 = 0;
while i < n {
let esc: u64 = rt::bytes::find_byte(seg, i, n, 27);
if esc >= n {
return;
}
if esc.wrapping_add(1) < n && seg[esc.wrapping_add(1) as usize] == b'[' {
let mut j: u64 = esc.wrapping_add(2);
let mut code: u64 = 0;
while j < n {
let c: u8 = seg[j as usize];
if c >= b'0' && c <= b'9' {
code = code.wrapping_mul(10).wrapping_add(c.wrapping_sub(b'0') as u64);
} else if c == b';' {
ans_apply_sgr_intensity(st, code);
code = 0;
} else {
if c == b'm' {
ans_apply_sgr_intensity(st, code);
}
j = j.wrapping_add(1);
break;
}
j = j.wrapping_add(1);
}
i = j;
} else {
i = esc.wrapping_add(1);
}
}
}

#[inline(always)]
pub(crate) fn ans_restore_intensity(o: &mut Vec<u8>, st: AnsIntensity) {
if st.bold {
o.extend_from_slice(b"\x1b[1m");
}
if st.dim {
o.extend_from_slice(b"\x1b[2m");
}
}

/// Emits lines in `s` (without trailing newline unless ended by an inline break) using `ctx`'s
/// active first/continuation prefixes, restoring active bold/dim intensity after any continuation
/// prefix that emits SGR 22 (tracked by `ctx.quote_bars`), and terminated by a single newline.
pub(crate) fn ans_emit_block_text(o: &mut Vec<u8>, bs: &[u8], open_sgr: &str, close_sgr: &str, ctx: &mut AnsCtx) {
if !ans_has_prefix(ctx) {
if !open_sgr.is_empty() {
rt::push_bytes(o, open_sgr.as_bytes());
}
o.extend_from_slice(bs);
if !close_sgr.is_empty() {
rt::push_bytes(o, close_sgr.as_bytes());
}
o.push(10);
ctx.at_first = false;
return;
}
let open_bs = open_sgr.as_bytes();
let n: u64 = bs.len() as u64;
let cont_resets: bool = ctx.quote_bars > 0;
let mut intensity: AnsIntensity = AnsIntensity { bold: false, dim: false };
let mut at: u64 = 0;
let mut first_ln: bool = true;
loop {
let nl: u64 = rt::bytes::find_byte(bs, at, n, 10);
let is_last: bool = nl >= n;
let line_len: u64 = nl.wrapping_sub(at).wrapping_add((if first_ln {
open_bs.len() as u64
} else {
0
})).wrapping_add((if is_last {
close_sgr.len() as u64
} else {
0
}));
if line_len > 0 {
ans_write_line_pfx(o, ctx);
if first_ln && !open_bs.is_empty() {
o.extend_from_slice(open_bs);
if cont_resets && !is_last {
ans_scan_intensity(open_bs, &mut intensity);
}
} else if cont_resets && !first_ln && nl > at {
ans_restore_intensity(o, intensity);
}
if nl > at {
o.extend_from_slice(&bs[at as usize..nl as usize]);
if cont_resets && !is_last {
ans_scan_intensity(&bs[at as usize..nl as usize], &mut intensity);
}
}
if is_last && !close_sgr.is_empty() {
rt::push_bytes(o, close_sgr.as_bytes());
}
o.push(10);
} else if !is_last {
if ctx.at_first && ctx.in_list {
ans_write_line_pfx(o, ctx);
}
o.push(10);
} else if !ctx.in_list {
o.push(10);
}
first_ln = false;
if is_last {
break;
}
at = nl.wrapping_add(1);
}
}

pub(crate) fn ans_capped_sum(colw: &[u64], cap: u64) -> u64 {
let mut sum: u64 = 0;
for &w in colw.iter() {
sum = sum + w.min(cap);
}
sum
}

/// Water-fills column widths down to `limit` (floor 3) in O(cols log max_width).
pub(crate) fn ans_shrink_cols(colw: &mut Vec<u64>, limit: u64) {
let mut hi: u64 = 0;
for i in 0..colw.len() as u64 {
if colw[i as usize] > hi {
hi = colw[i as usize];
}
}
if hi <= 3 {
return;
}
if ans_capped_sum(colw, 3) >= limit {
for item in colw.iter_mut() {
if *item > 3 {
*item = 3;
}
}
return;
}
let mut lo: u64 = 3;
while lo < hi {
let mid: u64 = lo + (hi - lo + 1) / 2;
if ans_capped_sum(colw, mid) <= limit {
lo = mid;
} else {
hi = mid - 1;
}
}
let mut rem: u64 = limit - ans_capped_sum(colw, lo);
for item in colw.iter_mut() {
if *item > lo {
if rem > 0 {
*item = lo + 1;
rem = rem - 1;
} else {
*item = lo;
}
}
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AnsCell {
pub(crate) st: u64,
pub(crate) en: u64,
pub(crate) vis: u64,
pub(crate) pooled: bool,
}

#[inline]
pub(crate) fn ans_record_cell(sb: &[u8], sp: Span, pool: &mut Vec<u8>, sc: &mut Inlines, outer: AnsStyle, gfm: bool) -> AnsCell {
if sp.start == sp.end {
return AnsCell { st: 0, en: 0, vis: 0, pooled: false };
}
let raw = &sb[sp.start as usize..sp.end as usize];
if ans_is_plain_ascii(raw, gfm, false) {
return AnsCell { st: sp.start, en: sp.end, vis: sp.end.wrapping_sub(sp.start), pooled: false };
}
let pst: u64 = pool.len() as u64;
if rt::bytes::find_byte(sb, sp.start, sp.end, 92) >= sp.end {
ans_inline_b(pool, raw, &mut sc.inl, outer);
} else {
sc.cell_buf.clear();
unescape_pipes_into(&mut sc.cell_buf, sb, sp.start, sp.end);
ans_inline_b(pool, &sc.cell_buf, &mut sc.inl, outer);
}
let pen: u64 = pool.len() as u64;
let mut k: u64 = pst;
while k < pen {
let hit: u64 = rt::bytes::find_byte2(pool, k, pen, 10, 9);
if hit >= pen {
break;
}
pool[hit as usize] = 32;
k = hit.wrapping_add(1);
}
let vis: u64 = ans_width_bytes(&pool[pst as usize..pen as usize]);
AnsCell { st: pst, en: pen, vis, pooled: true }
}

#[inline]
pub(crate) fn ans_pad_cell(o: &mut Vec<u8>, c: AnsCell, sb: &[u8], pool: &[u8], w: u64, align: Align) {
let bs = if c.pooled {
&pool[c.st as usize..c.en as usize]
} else {
&sb[c.st as usize..c.en as usize]
};
if c.vis <= w {
let pad: u64 = w.wrapping_sub(c.vis);
let left: u64 = match align {
Align::Right => pad,
Align::Center => pad / 2,
Align::Left | Align::None => 0,
};
if left > 0 {
out_repeat(o, 32, left);
}
if !bs.is_empty() {
o.extend_from_slice(bs);
}
if pad > left {
out_repeat(o, 32, pad.wrapping_sub(left));
}
} else if !c.pooled {
if w > 0 {
o.extend_from_slice(&bs[..w as usize]);
}
o.extend_from_slice(b"\x1b[0m");
} else {
let (end, used) = ans_fit_bytes(bs, w);
if end == INL_NONE {
ans_pad(o, &rt::text::from_utf8_lossy(bs), c.vis, w, align);
return;
}
let pad: u64 = w.wrapping_sub(used);
let left: u64 = match align {
Align::Right => pad,
Align::Center => pad / 2,
Align::Left | Align::None => 0,
};
if left > 0 {
out_repeat(o, 32, left);
}
if end > 0 {
o.extend_from_slice(&bs[..end as usize]);
}
o.extend_from_slice(b"\x1b[0m");
if pad > left {
out_repeat(o, 32, pad.wrapping_sub(left));
}
}
}

pub(crate) fn ans_render_table(o: &mut Vec<u8>, sb: &[u8], body_at: u64, heads: &[TableColumn], width: u64, sc: &mut Inlines, ctx: &mut AnsCtx) {
let cols = heads.len() as u64;
let gfm: bool = matches!(sc.inl.flavor, Flavor::Gfm);
let mut pool: Vec<u8> = Vec::with_capacity(0);
let mut headc: Vec<AnsCell> = Vec::with_capacity(cols as usize);
let mut colw: Vec<u64> = Vec::with_capacity(cols as usize);
for i in 0..cols {
let cell: AnsCell = ans_record_cell(sb, heads[i as usize].cell, &mut pool, sc, AnsStyle { bold: 1, italic: 0, underline: 0, strike: 0 }, gfm);
colw.push(cell.vis);
headc.push(cell);
}
let mut next: u64 = body_at;
let mut cells: Vec<AnsCell> = Vec::new();
let mut presents: Vec<u64> = Vec::new();
let mut widths: Vec<u64> = Vec::new();
let mut padded: u64 = 0;
let escape: u64 = rt::bytes::find_byte(sb, body_at, sb.len() as u64, 92);
while next < sb.len() as u64 {
let l3: Line = line_at_b(sb, next);
split_row_spans_ex(sb, l3.at, l3.end, escape < l3.end, &mut sc.rspans);
let keep: u64 = (sc.rspans.len() as u64).min(cols);
for c in 0..keep {
let cell: AnsCell = { let sp = sc.rspans[c as usize]; ans_record_cell(sb, sp, &mut pool, sc, AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 }, gfm) };
if cell.vis > colw[c as usize] {
colw[c as usize] = cell.vis;
}
cells.push(cell);
}
presents.push(keep);
widths.push(row_width(cols, keep, l3.next, &mut padded));
next = l3.next;
}
let gap: u64 = cols.wrapping_sub(1).wrapping_mul(3);
let mut total: u64 = gap;
for i in 0..cols {
total = total.wrapping_add(colw[i as usize]);
}
if total > width {
ans_shrink_cols(&mut colw, if width > gap {
width.wrapping_sub(gap)
} else {
0
});
}
let pview = &pool[..];
ans_write_line_pfx(o, ctx);
for i in 0..cols {
if i > 0 {
o.extend_from_slice(b" \xe2\x94\x82 ");
}
o.extend_from_slice(b"\x1b[1m");
ans_pad_cell(o, headc[i as usize], sb, pview, colw[i as usize], heads[i as usize].align);
o.extend_from_slice(b"\x1b[22m");
}
o.push(10);
ans_write_line_pfx(o, ctx);
for k in 0..cols {
if k > 0 {
o.extend_from_slice(b"\xe2\x94\x80\xe2\x94\xbc\xe2\x94\x80");
}
ans_dashes(o, colw[k as usize]);
}
o.push(10);
let mut cell_idx: u64 = 0;
let empty_cell: AnsCell = AnsCell { st: 0, en: 0, vis: 0, pooled: false };
for r in 0..presents.len() as u64 {
let present: u64 = presents[r as usize];
let emit_cols: u64 = widths[r as usize];
let row_base: u64 = cell_idx;
cell_idx = cell_idx.wrapping_add(present);
ans_write_line_pfx(o, ctx);
for c in 0..emit_cols {
if c > 0 {
o.extend_from_slice(b" \xe2\x94\x82 ");
}
ans_pad_cell(o, if c < present {
cells[row_base.wrapping_add(c) as usize]
} else {
empty_cell
}, sb, pview, colw[c as usize], heads[c as usize].align);
}
o.push(10);
}
}

pub(crate) const DASH_CHUNK: u64 = 60;

pub(crate) const DASHES_60: &str = "────────────────────────────────────────────────────────────";

pub(crate) fn ans_dashes(o: &mut Vec<u8>, count: u64) {
let mut rem = count;
let bytes: &[u8] = DASHES_60.as_bytes();
while rem >= DASH_CHUNK {
o.extend_from_slice(bytes);
rem -= DASH_CHUNK;
}
if rem > 0 {
o.extend_from_slice(&bytes[..(rem * 3) as usize]);
}
}

pub(crate) fn ans_pad(o: &mut Vec<u8>, cell: &str, vis: u64, w: u64, align: Align) {
let (end, used, reset) = if vis <= w {
(cell.len() as u64, vis, false)
} else {
let (i, n) = ans_fit_prefix(cell, w);
(i, n, true)
};
let pad: u64 = w - used;
let left: u64 = match align {
Align::Right => pad,
Align::Center => pad / 2,
Align::Left | Align::None => 0,
};
if left > 0 {
out_repeat(o, 32, left);
}
let bs = cell.as_bytes();
if end > 0 {
o.extend_from_slice(&bs[..end as usize]);
}
if reset {
rt::push_bytes(o, "\x1b[0m".as_bytes());
}
if pad > left {
out_repeat(o, 32, pad - left);
}
}

/// A terminal prefix is presentation, not syntax. Cap it so that a long
/// sequence of lazy continuation lines cannot expand by the nesting depth.
pub(crate) const PREFIX_LIMIT: u64 = 32;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Prefix {
pub(crate) width: u64,
pub(crate) first: bool,
pub(crate) in_list: bool,
pub(crate) lead: u64,
pub(crate) cont: u64,
pub(crate) lead_dim: bool,
pub(crate) cont_dim: bool,
}

pub(crate) fn ans_code(o: &mut Vec<u8>, text: &[u8], ctx: &mut AnsCtx) {
let prefix = ans_has_prefix(ctx);
if !prefix && ans_ctrl_at(text, 0, true) == text.len() as u64 {
let n: u64 = text.len() as u64;
let mut buf: [u8; 512] = [0u8; 512];
let mut bp: u64 = 4;
stage_copy32(&mut buf, 0, b"\x1b[2m");
let mut at: u64 = 0;
let mut lb: u64 = 0;
let mut lm: u64 = 0;
let mut la: u64 = 0;
while at < n {
while lm == 0 && n.wrapping_sub(la) >= 32 {
lb = la;
lm = U8x32::load(text, la as usize).eq(U8x32::splat(10u8)).bitmask() as u64;
la = la.wrapping_add(32);
}
let nl: u64 = if lm != 0 {
let h = lb.wrapping_add(lm.trailing_zeros() as u64);
lm = lm & lm.wrapping_sub(1);
h
} else {
let mut h = la;
while h < n && text[h as usize] != 10 {
h = h.wrapping_add(1);
}
la = if h < n {
h.wrapping_add(1)
} else {
n
};
h
};
let llen: u64 = nl.wrapping_sub(at);
if llen <= 128 {
if bp.wrapping_add(llen).wrapping_add(3) > 512 {
stage_flush(o, &buf, &mut bp);
}
buf[bp as usize] = 32;
buf[bp.wrapping_add(1) as usize] = 32;
bp = bp.wrapping_add(2);
stage_copy(&mut buf, bp, &text[at as usize..nl as usize]);
bp = bp.wrapping_add(llen);
buf[bp as usize] = 10;
bp = bp.wrapping_add(1);
} else {
stage_flush(o, &buf, &mut bp);
o.extend_from_slice(b"  ");
out_line(o, &text[at as usize..nl as usize]);
}
at = if nl < n {
nl.wrapping_add(1)
} else {
n
};
}
stage_put(o, &mut buf, &mut bp, b"\x1b[22m");
stage_flush(o, &buf, &mut bp);
ctx.at_first = false;
return;
}
if !prefix {
rt::push_bytes(o, "\x1b[2m".as_bytes());
}
let mut at: u64 = 0;
while at < text.len() as u64 {
let line = line_at_b(text, at);
if prefix {
ans_write_line_pfx(o, ctx);
rt::push_bytes(o, "\x1b[2m".as_bytes());
}
rt::push_bytes(o, "  ".as_bytes());
ans_push_clean(o, &text[at as usize..line.end as usize]);
if prefix {
rt::push_bytes(o, "\x1b[22m".as_bytes());
}
o.push(b'\n');
at = line.next;
}
if !prefix {
rt::push_bytes(o, "\x1b[22m".as_bytes());
ctx.at_first = false;
}
}

/// Appends one list-item marker to `ctx.lead`, matches its visible column width in spaces on
/// `ctx.cont`, and returns that marker width in columns.
pub(crate) fn ans_item(ctx: &mut AnsCtx, number: Option<u64>, task: TaskState) -> u64 {
if !ctx.at_first {
ctx.lead.clear();
rt::push_bytes(&mut ctx.lead, &ctx.cont);
}
let mut marker_width: u64 = if let Some(n) = number {
rt::push_bytes(&mut ctx.lead, "\x1b[2m".as_bytes());
let digits_start = ctx.lead.len() as u64;
rt::bytes::bytes_::push_u64(&mut ctx.lead, n);
let digits = ctx.lead.len() as u64 - digits_start;
rt::push_bytes(&mut ctx.lead, ".\x1b[22m ".as_bytes());
digits + 2
} else {
rt::push_bytes(&mut ctx.lead, "\x1b[2m• \x1b[22m".as_bytes());
2
};
match task {
TaskState::Checked => {
rt::push_bytes(&mut ctx.lead, "[x] ".as_bytes());
marker_width += 4;
},
TaskState::Unchecked => {
rt::push_bytes(&mut ctx.lead, "[ ] ".as_bytes());
marker_width += 4;
},
TaskState::None => {},
}
ctx.cont.resize((ctx.cont.len() as u64 + marker_width) as usize, b' ');
ctx.lead_qdim = false;
ctx.cont_qdim = false;
ctx.at_first = true;
ctx.in_list = true;
marker_width
}

pub(crate) fn ans_leaf(o: &mut Vec<u8>, event: Block, s: &[u8], heads: &[TableColumn], width: u64, ctx: &mut AnsCtx, sc: &mut Inlines) {
match event {
Block::Heading { level, text } => {
let (style, outer) = if level <= 2 {
(Str::lit("\x1b[1m\x1b[4m"), AnsStyle { bold: 1, underline: 1, italic: 0, strike: 0 })
} else {
(Str::lit("\x1b[1m"), AnsStyle { bold: 1, italic: 0, underline: 0, strike: 0 })
};
ans_emit_inline(o, &s[text.start as usize..text.end as usize], width, &style, "\x1b[0m", outer, ctx, sc);
},
Block::Para { text, .. } => ans_emit_inline(o, &s[text.start as usize..text.end as usize], width, "", "", AnsStyle { bold: 0, italic: 0, underline: 0, strike: 0 }, ctx, sc),
Block::Rule => {
ans_write_line_pfx(o, ctx);
rt::push_bytes(o, "\x1b[2m".as_bytes());
ans_dashes(o, width.min(DASH_CHUNK));
rt::push_bytes(o, "\x1b[22m\n".as_bytes());
},
Block::Code { text, .. } | Block::Raw(text) => ans_code(o, &s[text.start as usize..text.end as usize], ctx),
Block::Table { text, layout } => {
ans_render_table(o, &s[text.start as usize..text.end as usize], layout.body, &heads[layout.start as usize..layout.end as usize], width, sc, ctx);
},
Block::Quote(..) | Block::EndQuote(..) | Block::EndList { .. } | Block::Item { .. } | Block::EndItem => {},
}
}

/// Restore prefix lengths on container exit instead of rendering nested
/// blocks into temporary strings. A single bit carries inter-block spacing
/// across the batches a streaming caller writes.
pub(crate) fn ans_blocks(o: &mut Vec<u8>, events: &[Block], s: &[u8], heads: &[TableColumn], columns: u64, first: &mut bool, sc: &mut Inlines) {
let mut ctx = ans_ctx_new();
let mut stack: Vec<Prefix> = Vec::new();
let mut width = columns;
for &event in events.iter() {
let times = match event {
Block::Quote(count) | Block::EndQuote(count) | Block::EndList { count, .. } => count,
_ => 1,
};
for _ in 0..times {
if matches!(event, Block::EndQuote(..) | Block::EndItem | Block::EndList { .. }) {
let saved = stack[stack.len() - 1];
stack.truncate(stack.len() - 1);
if (stack.len() as u64) < PREFIX_LIMIT {
if !matches!(event, Block::EndQuote(..)) {
if ctx.at_first {
ans_write_line_pfx(o, &mut ctx);
o.push(b'\n');
}
ctx.cont.truncate(saved.cont as usize);
} else {
if ctx.at_first {
ans_pop_qbar(&mut ctx.lead, saved.lead, saved.lead_dim);
ctx.lead_qdim = saved.lead_dim;
}
ans_pop_qbar(&mut ctx.cont, saved.cont, saved.cont_dim);
ctx.quote_bars -= 1;
}
ctx.cont_qdim = saved.cont_dim;
}
ctx.in_list = saved.in_list;
*first = saved.first;
width = saved.width;
continue;
}
if !matches!(event, Block::Item { position: ItemPosition::Next, .. }) {
if !*first && !ctx.in_list {
o.push(b'\n');
}
*first = false;
}
if matches!(event, Block::Quote(..) | Block::Item { .. }) {
stack.push(Prefix { width, first: *first, in_list: ctx.in_list, lead: ctx.lead.len() as u64, cont: ctx.cont.len() as u64, lead_dim: ctx.lead_qdim, cont_dim: ctx.cont_qdim });
*first = true;
if stack.len() as u64 > PREFIX_LIMIT {
continue;
}
if let Block::Item { kind, task, .. } = event {
let number: Option<u64> = match kind {
ListKind::Bullet => None,
ListKind::Ordered(start) => Some(start),
};
let step = ans_item(&mut ctx, number, task);
width = ans_nest_width(width, step);
} else {
if ctx.at_first {
ans_push_qbar(&mut ctx.lead, &mut ctx.lead_qdim);
}
ans_push_qbar(&mut ctx.cont, &mut ctx.cont_qdim);
ctx.quote_bars += 1;
width = ans_nest_width(width, 4);
}
} else {
ans_leaf(o, event, s, heads, width, &mut ctx, sc);
}
}
}
}
