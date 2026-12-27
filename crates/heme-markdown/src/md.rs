//! `pkg/md/md.blood`.
use crate::*;

/// The eleven Markdown inline specials (`\`, `` ` ``, `*`, `_`, `~`, `[`, `]`, `!`, `<`, `&`, `\n`) as two
/// 16-entry nibble tables for `simd_swizzle`: bit `h` of `INLINE_LOW[i]` is set exactly when byte
/// `h << 4 | i` is a special, and `INLINE_HIGH[h]` holds that one bit, so the two agree only on a
/// special. Each table repeats every 16 bytes because `simd_swizzle` selects within one lane.
pub(crate) const INLINE_LOW32: [u8; 32] = [0x40, 0x04, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x20, 0x28, 0x20, 0x80, 0x20, 0x40, 0x04, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x05, 0x20, 0x28, 0x20, 0x80, 0x20];

pub(crate) const INLINE_HIGH32: [u8; 32] = [0x01, 0x00, 0x04, 0x08, 0x00, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x08, 0x00, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

pub(crate) const INLINE_LUT: [u8; 256] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// Combined inline-special (excluding `\n`) + XHTML-escape (`\x00 & < > "`) nibble tables.
pub(crate) const PLAIN_XHTML_LOW32: [u8; 32] = [0x41, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x20, 0x28, 0x20, 0x88, 0x20, 0x41, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x04, 0x20, 0x28, 0x20, 0x88, 0x20];

pub(crate) const PLAIN_XHTML_HIGH32: [u8; 32] = [0x01, 0x00, 0x04, 0x08, 0x00, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x08, 0x00, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

/// Combined inline-special (excluding `\n`) + HTML-escape (`\x00 & < > " '`) nibble tables.
pub(crate) const PLAIN_HTML_LOW32: [u8; 32] = [0x41, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x20, 0x28, 0x20, 0x88, 0x20, 0x41, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x04, 0x00, 0x00, 0x04, 0x20, 0x28, 0x20, 0x88, 0x20];

/// Combined inline-special (excluding `\n`) + XHTML-escape + `:` / `@` (GFM autolink triggers).
pub(crate) const PLAIN_GFM_LOW32: [u8; 32] = [0x51, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x0c, 0x20, 0x28, 0x20, 0x88, 0x20, 0x51, 0x04, 0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x0c, 0x20, 0x28, 0x20, 0x88, 0x20];

pub(crate) const PLAIN_GFM_HIGH32: [u8; 32] = [0x01, 0x00, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

pub(crate) const PLAIN_XHTML_LUT: [u8; 256] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

pub(crate) const PLAIN_HTML_LUT: [u8; 256] = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[inline(always)]
pub(crate) fn plain_nibble_vec32(v: U8x32, lo_tbl: U8x32, hi_tbl: U8x32) -> U8x32 {
let lo = lo_tbl.swizzle(v & U8x32::splat(15));
let hi = hi_tbl.swizzle(v >> U8x32::splat(4));
lo & hi
}

/// True when `s` contains no inline special (other than `\n`), no HTML escape, and (when `gfm`)
/// no `:`, `@`, or adjacent `ww`. Callers verify no `\n` is preceded by trailing whitespace.
pub(crate) fn is_plain_para_gfm(s: &[u8]) -> bool {
let n: u64 = s.len() as u64;
let lo = U8x32::from_array(PLAIN_GFM_LOW32);
let hi = U8x32::from_array(PLAIN_GFM_HIGH32);
let zero = U8x32::splat(0);
let w_splat = U8x32::splat(119);
let mut at: u64 = 0;
let mut prev_w: bool = false;
if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while at <= lim64 {
let w0_: &[_; 64] = rt::window(s, at);
let v0 = U8x32::load(w0_, 0);
let v1 = U8x32::load(w0_, 32);
let h0 = plain_nibble_vec32(v0, lo, hi);
let h1 = plain_nibble_vec32(v1, lo, hi);
if (!(h0 | h1).eq(zero)).any() {
return false;
}
let w0: u64 = v0.eq(w_splat).bitmask() as u64;
let w1: u64 = v1.eq(w_splat).bitmask() as u64;
let ww: u64 = w0 | (w1 << 32u64);
let prev_bit: u64 = if prev_w {
1
} else {
0
};
if (ww & ((ww << 1u64) | prev_bit)) != 0 {
return false;
}
prev_w = (ww >> 63u64) != 0;
at = at.wrapping_add(64);
}
}
if n >= 32 && at <= n.wrapping_sub(32) {
let v = U8x32::load(s, at as usize);
if (!plain_nibble_vec32(v, lo, hi).eq(zero)).any() {
return false;
}
let w: u64 = v.eq(w_splat).bitmask() as u64;
let prev_bit: u64 = if prev_w {
1
} else {
0
};
if (w & ((w << 1u64) | prev_bit)) != 0 {
return false;
}
prev_w = (w >> 31u64) != 0;
at = at.wrapping_add(32);
}
while at < n {
let b: u8 = s[at as usize];
if (b != 10 && PLAIN_XHTML_LUT[b as u64 as usize] != 0) || b == b':' || b == b'@' {
return false;
}
if b == b'w' {
if prev_w {
return false;
}
prev_w = true;
} else {
prev_w = false;
}
at = at.wrapping_add(1);
}
true
}

/// True when `s` contains no inline special (other than `\n`) and no HTML/XHTML escape.
pub(crate) fn is_plain_para_noauto(s: &[u8], xhtml: bool) -> bool {
let n: u64 = s.len() as u64;
let lo = U8x32::from_array(if xhtml {
PLAIN_XHTML_LOW32
} else {
PLAIN_HTML_LOW32
});
let hi = U8x32::from_array(PLAIN_XHTML_HIGH32);
let zero = U8x32::splat(0);
let mut at: u64 = 0;
if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while at <= lim64 {
let h0 = plain_nibble_vec32(U8x32::load(s, at as usize), lo, hi);
let h1 = plain_nibble_vec32(U8x32::load(s, at.wrapping_add(32) as usize), lo, hi);
if (!(h0 | h1).eq(zero)).any() {
return false;
}
at = at.wrapping_add(64);
}
}
if n >= 32 && at <= n.wrapping_sub(32) {
if (!plain_nibble_vec32(U8x32::load(s, at as usize), lo, hi).eq(zero)).any() {
return false;
}
at = at.wrapping_add(32);
}
while at < n {
let b: u8 = s[at as usize];
if b != 10 {
if xhtml {
if PLAIN_XHTML_LUT[b as u64 as usize] != 0 {
return false;
}
} else if PLAIN_HTML_LUT[b as u64 as usize] != 0 {
return false;
}
}
at = at.wrapping_add(1);
}
true
}

/// True when `s` has no backtick, newline, or HTML/XHTML escape byte.
#[inline(always)]
pub(crate) fn is_plain_code_short(s: &[u8], xhtml: bool) -> bool {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
if xhtml {
while i < n {
let b: u8 = s[i as usize];
if b == 96 || b == 10 || is_xhtml_escape(b) {
return false;
}
i = i.wrapping_add(1);
}
} else {
while i < n {
let b: u8 = s[i as usize];
if b == 96 || b == 10 || is_html_escape(b) {
return false;
}
i = i.wrapping_add(1);
}
}
true
}

/// True when single-line `s` (no `\n` or `\n` causes `false`) has no inline special or escape.
#[inline(always)]
pub(crate) fn is_plain_cell_short(s: &[u8], xhtml: bool) -> bool {
let n: u64 = s.len() as u64;
let mut i: u64 = 0;
if xhtml {
while i < n {
if PLAIN_XHTML_LUT[s[i as usize] as u64 as usize] != 0 {
return false;
}
i = i.wrapping_add(1);
}
} else {
while i < n {
if PLAIN_HTML_LUT[s[i as usize] as u64 as usize] != 0 {
return false;
}
i = i.wrapping_add(1);
}
}
true
}

/// Which byte class ends a run of plain text: the eleven Markdown inline specials, or the six bytes
/// HTML escapes (`\x00`, `&`, `<`, `>`, `"`, `'`).
#[derive(Clone, Copy, Debug)]
pub enum EscapeStop {
Inline,
Html,
}

#[inline(always)]
pub(crate) fn inline_mask32(bs: &[u8], at: u64) -> u64 {
let v = U8x32::load(bs, at as usize);
let lo = U8x32::from_array(INLINE_LOW32).swizzle(v & U8x32::splat(15));
let hi = U8x32::from_array(INLINE_HIGH32).swizzle(v >> U8x32::splat(4));
(!(lo & hi).eq(U8x32::splat(0u8))).bitmask() as u64
}

#[inline(always)]
pub(crate) fn inline_mask16(bs: &[u8], at: u64) -> u64 {
let v = U8x16::load(bs, at as usize);
let lo = U8x16::load(&INLINE_LOW32, 0).swizzle(v & U8x16::splat(15));
let hi = U8x16::load(&INLINE_HIGH32, 0).swizzle(v >> U8x16::splat(4));
(!(lo & hi).eq(U8x16::splat(0u8))).bitmask() as u64
}

#[inline(always)]
pub(crate) fn xhtml_mask32_v(v: U8x32) -> M8x32 {
v.eq(U8x32::splat(0u8)) | v.eq(U8x32::splat(38u8)) | v.eq(U8x32::splat(60u8)) | v.eq(U8x32::splat(62u8)) | v.eq(U8x32::splat(34u8))
}

#[inline(always)]
pub(crate) fn xhtml_mask16_v(v: U8x16) -> M8x16 {
v.eq(U8x16::splat(0u8)) | v.eq(U8x16::splat(38u8)) | v.eq(U8x16::splat(60u8)) | v.eq(U8x16::splat(62u8)) | v.eq(U8x16::splat(34u8))
}

/// First inline-special byte in `bs[from..to]`, or `to`; caches the winning 32-byte mask
/// in `(mbase, mmask)` without an extra SIMD load.
pub(crate) fn inline_special_at_cur(bs: &[u8], from: u64, to: u64, mbase: &mut u64, mmask: &mut u64) -> u64 {
let lim: u64 = if to <= bs.len() as u64 {
to
} else {
bs.len() as u64
};
if from >= lim {
return lim;
}
let sub = &bs[..lim as usize];
let mut at: u64 = from;
if lim.wrapping_sub(at) < 16 {
while at < lim && INLINE_LUT[sub[at as usize] as u64 as usize] == 0 {
at = at.wrapping_add(1);
}
return at;
}
if lim >= 64 {
let lim64: u64 = lim.wrapping_sub(64);
let lo = U8x32::from_array(INLINE_LOW32);
let hi = U8x32::from_array(INLINE_HIGH32);
while at <= lim64 {
let m0 = (!plain_nibble_vec32(U8x32::load(sub, at as usize), lo, hi).eq(U8x32::splat(0u8))).bitmask() as u64;
if m0 != 0 {
*mbase = at;
*mmask = m0;
return at.wrapping_add(m0.trailing_zeros() as u64);
}
let m1 = (!plain_nibble_vec32(U8x32::load(sub, at.wrapping_add(32) as usize), lo, hi).eq(U8x32::splat(0u8))).bitmask() as u64;
if m1 != 0 {
*mbase = at.wrapping_add(32);
*mmask = m1;
return at.wrapping_add(32).wrapping_add(m1.trailing_zeros() as u64);
}
at = at.wrapping_add(64);
}
}
if lim >= 32 && at <= lim.wrapping_sub(32) {
let m = inline_mask32(sub, at);
if m != 0 {
*mbase = at;
*mmask = m;
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
if lim >= 16 && at <= lim.wrapping_sub(16) {
let m = inline_mask16(sub, at);
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(16);
}
if at < lim {
let base: u64 = lim.wrapping_sub(16);
let hit: u64 = inline_mask16(sub, base) & !rt::u64_::mask_below(at.wrapping_sub(base));
if hit != 0 {
return base.wrapping_add(hit.trailing_zeros() as u64);
}
}
lim
}

#[inline(always)]
pub(crate) fn inline_special_at(bs: &[u8], from: u64, to: u64) -> u64 {
let mut mb: u64 = 0;
let mut mm: u64 = 0;
inline_special_at_cur(bs, from, to, &mut mb, &mut mm)
}

#[cold]
pub(crate) fn stage_flush_put(o: &mut Out, buf: &[u8], pos: u64, src: &[u8]) -> u64 {
if pos > 0 {
out_bytes(o, &buf[..pos as usize]);
}
if !src.is_empty() {
out_bytes(o, src);
}
0
}

#[inline(always)]
pub(crate) fn stage_flush(o: &mut Out, buf: &[u8], pos: &mut u64) {
if *pos > 0 {
*pos = stage_flush_put(o, buf, *pos, &buf[..0]);
}
}

#[inline(always)]
pub(crate) fn stage_copy32(buf: &mut [u8], pos: u64, src: &[u8]) {
let n: u64 = src.len() as u64;
if n >= 8 {
if n <= 16 {
store_u64_le(buf, pos, load_u64_le(src, 0));
store_u64_le(buf, pos.wrapping_add(n).wrapping_sub(8), load_u64_le(src, n.wrapping_sub(8)));
} else {
U8x16::load(src, 0).store(buf, pos as usize);
U8x16::load(src, n.wrapping_sub(16) as usize).store(buf, pos.wrapping_add(n).wrapping_sub(16) as usize);
}
} else if n >= 4 {
store_u32_le(buf, pos, load_u32_le(src, 0));
store_u32_le(buf, pos.wrapping_add(n).wrapping_sub(4), load_u32_le(src, n.wrapping_sub(4)));
} else if n > 0 {
let mid: u64 = n >> 1u64;
buf[pos as usize] = src[0];
buf[pos.wrapping_add(mid) as usize] = src[mid as usize];
buf[pos.wrapping_add(n).wrapping_sub(1) as usize] = src[n.wrapping_sub(1) as usize];
}
}

/// Copies `src` into `buf[pos..]` (caller guarantees `pos + src.len <= buf.len`).
/// Uses 32-byte overlapping SIMD stores above 32 bytes and `stage_copy32` below.
#[inline(always)]
pub(crate) fn stage_copy(buf: &mut [u8], pos: u64, src: &[u8]) {
let n: u64 = src.len() as u64;
if n <= 32 {
stage_copy32(buf, pos, src);
return;
}
let mut k: u64 = 0;
while n.wrapping_sub(k) >= 32 {
U8x32::load(src, k as usize).store(buf, pos.wrapping_add(k) as usize);
k = k.wrapping_add(32);
}
if k < n {
U8x32::load(src, n.wrapping_sub(32) as usize).store(buf, pos.wrapping_add(n).wrapping_sub(32) as usize);
}
}

/// Appends `src` to stack buffer `buf[pos..]` when `<= 128` bytes fit,
/// flushing to `o` only on overflow or long slices.
#[inline(always)]
pub(crate) fn stage_put(o: &mut Out, buf: &mut [u8], pos: &mut u64, src: &[u8]) {
let n: u64 = src.len() as u64;
if n <= 128 && (*pos).wrapping_add(n) <= buf.len() as u64 {
stage_copy(buf, *pos, src);
*pos = (*pos).wrapping_add(n);
} else {
*pos = stage_flush_put(o, buf, *pos, src);
}
}

/// First XHTML-escaped byte (`\x00 & < > "`) or `extra1` / `extra2` in `bs[from..to]`, or `to`.
/// Index arithmetic stays within `0..=lim_to <= bs.len`.
#[inline(always)]
pub(crate) fn esc_special_at(bs: &[u8], from: u64, to: u64, extra1: u8, extra2: u8) -> u64 {
let lim_to: u64 = if to <= bs.len() as u64 {
to
} else {
bs.len() as u64
};
if from >= lim_to {
return lim_to;
}
let sub = &bs[..lim_to as usize];
let mut at: u64 = from;
if lim_to.wrapping_sub(at) < 16 {
while at < lim_to && sub[at as usize] != extra1 && sub[at as usize] != extra2 && !is_xhtml_escape(sub[at as usize]) {
at = at.wrapping_add(1);
}
return at;
}
let e1_32 = U8x32::splat(extra1);
let e2_32 = U8x32::splat(extra2);
if lim_to >= 64 {
let lim64: u64 = lim_to.wrapping_sub(64);
while at <= lim64 {
let w1_: &[_; 64] = rt::window(sub, at);
let v0 = U8x32::load(w1_, 0);
let v1 = U8x32::load(w1_, 32);
let k0 = xhtml_mask32_v(v0) | v0.eq(e1_32) | v0.eq(e2_32);
let k1 = xhtml_mask32_v(v1) | v1.eq(e1_32) | v1.eq(e2_32);
if (k0 | k1).any() {
let m0 = k0.bitmask() as u64;
if m0 != 0 {
return at.wrapping_add(m0.trailing_zeros() as u64);
}
return at.wrapping_add(32).wrapping_add((k1.bitmask() as u64).trailing_zeros() as u64);
}
at = at.wrapping_add(64);
}
}
if lim_to >= 32 && at <= lim_to.wrapping_sub(32) {
let v = U8x32::load(sub, at as usize);
let m = (xhtml_mask32_v(v) | v.eq(e1_32) | v.eq(e2_32)).bitmask() as u64;
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(32);
}
let e1_16 = U8x16::splat(extra1);
let e2_16 = U8x16::splat(extra2);
if lim_to >= 16 && at <= lim_to.wrapping_sub(16) {
let v = U8x16::load(sub, at as usize);
let m = (xhtml_mask16_v(v) | v.eq(e1_16) | v.eq(e2_16)).bitmask() as u64;
if m != 0 {
return at.wrapping_add(m.trailing_zeros() as u64);
}
at = at.wrapping_add(16);
}
if at < lim_to {
let base: u64 = lim_to.wrapping_sub(16);
let v = U8x16::load(sub, base as usize);
let hit: u64 = (xhtml_mask16_v(v) | v.eq(e1_16) | v.eq(e2_16)).bitmask() as u64 & !rt::u64_::mask_below(at.wrapping_sub(base));
if hit != 0 {
return base.wrapping_add(hit.trailing_zeros() as u64);
}
}
lim_to
}

/// First HTML-escaped byte (`\x00 & < > " '`) in `bs[from..to]`, or `to`.
pub(crate) fn html_special_at(bs: &[u8], from: u64, to: u64) -> u64 {
esc_special_at(bs, from, to, 39, 0)
}

/// First XHTML-escaped byte (`\x00 & < > "`, leaving `'` verbatim) in `bs[from..to]`, or `to`.
pub(crate) fn xhtml_special_at(bs: &[u8], from: u64, to: u64) -> u64 {
esc_special_at(bs, from, to, 0, 0)
}

#[inline(always)]
pub(crate) fn is_html_escape(b: u8) -> bool {
b == 0 || b == 38 || b == 60 || b == 62 || b == b'"' || b == b'\''
}

#[inline(always)]
pub(crate) fn is_xhtml_escape(b: u8) -> bool {
b == 0 || b == 38 || b == 60 || b == 62 || b == b'"'
}

/// Document uses bmd's HTML5 style (slugs and compact void tags). CommonMark
/// and Gfm use the respective reference HTML conventions, including URL quoting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
Document,
CommonMark,
Gfm,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
pub flavor: Flavor,
pub unsafe_html: bool,
pub heading_ids: bool,
}

impl Options {
pub fn plain() -> Options {
Options { flavor: Flavor::Document, unsafe_html: false, heading_ids: true }
}
}

impl Options {
/// Both dialects keep the safe URL policy and escape HTML unless explicitly trusted.
pub fn commonmark() -> Options {
Options { flavor: Flavor::CommonMark, heading_ids: false, unsafe_html: false }
}
}

impl Options {
pub fn gfm() -> Options {
Options { flavor: Flavor::Gfm, heading_ids: false, unsafe_html: false }
}
}

/// Reuse growable storage across output batches without zero-filling spare
/// capacity. Backed by `std.bytes.Bytes` so allocation leaves untouched tail
/// pages unfaulted, growth can `realloc` in place instead of copying into a
/// fresh zeroed block, and `Out.finish` transfers valid UTF-8 into a `str`
/// without copying.
#[derive(Clone, Debug)]
pub struct Out {
pub(crate) data: Bytes,
}

impl Out {
pub fn new(cap: u64) -> Out {
Out { data: Bytes::with_capacity(cap as usize) }
}
}

#[inline(always)]
pub(crate) fn out_len(o: &Out) -> u64 {
o.data.len() as u64
}

#[inline(always)]
pub(crate) fn out_truncate(o: &mut Out, n: u64) {
o.data.truncate(n as usize);
}

#[inline(always)]
pub(crate) fn out_reserve(o: &mut Out, extra: u64) {
bytes_reserve(&mut o.data, extra);
}

impl Out {
#[inline(always)]
pub fn raw(&mut self, s: &str) {
rt::push_bytes(&mut self.data, s.as_bytes());
}
}

#[inline(always)]
pub(crate) fn out_bytes(o: &mut Out, bs: &[u8]) {
rt::push_bytes(&mut o.data, bs);
}

#[inline(always)]
pub(crate) fn out_byte(o: &mut Out, b: u8) {
rt::push_byte(&mut o.data, b);
}

#[inline(always)]
pub(crate) fn out_line(o: &mut Out, bs: &[u8]) {
if !bs.is_empty() {
bytes_reserve(&mut o.data, bs.len() as u64 + 1);
rt::push_bytes(&mut o.data, bs);
}
rt::push_byte(&mut o.data, b'\n');
}

#[inline(always)]
pub(crate) fn out_wrap_para(o: &mut Out, bs: &[u8]) {
bytes_reserve(&mut o.data, bs.len() as u64 + 8);
rt::push_bytes(&mut o.data, b"<p>");
if !bs.is_empty() {
rt::push_bytes(&mut o.data, bs);
}
rt::push_bytes(&mut o.data, b"</p>\n");
}

#[inline(always)]
pub(crate) fn out_view_range(o: &Out, from: u64, to: u64) -> &[u8] {
&o.data[from as usize..to as usize]
}

#[inline(always)]
pub(crate) fn out_byte_at(o: &Out, i: u64) -> u8 {
o.data[i as usize]
}

#[inline(always)]
pub(crate) fn out_set_byte(o: &mut Out, i: u64, v: u8) {
o.data[i as usize] = v;
}

pub(crate) fn out_repeat(o: &mut Out, b: u8, count: u64) {
if count == 0 {
return;
}
o.data.resize((o.data.len() as u64 + count) as usize, b);
}

/// Repeat a non-empty slice `count` times via doubling copies inside one reservation.
pub(crate) fn out_repeat_bytes(o: &mut Out, tag: &[u8], count: u64) {
if count == 0 || tag.is_empty() {
return;
}
if count == 1 {
rt::push_bytes(&mut o.data, tag);
return;
}
let total = tag.len() as u64 * count;
let _ = write_spare(&mut o.data, total, |w| {
w.push_bytes(tag);
let mut written = tag.len() as u64;
while written < total {
let take = written.min(total - written);
w.copy_within(written, take);
written += take;
}
});
}

impl Out {
pub fn num(&mut self, n: u64) {
rt::bytes::bytes_::push_u64(&mut self.data, n);
}
}

impl Out {
pub fn finish(self) -> Str {
let Out { data } = self;
rt::bytes::bytes_::into_str_lossy(data)
}
}

#[inline(always)]
pub(crate) fn md_is_ascii_space(b: u8) -> bool {
b == 32 || b == 9 || b == 10 || b == 12 || b == 13
}

impl Out {
/// Borrow a batch directly for a byte sink, then reuse its storage.
#[inline(always)]
pub fn view_of(&self) -> &[u8] {
&self.data
}
}

impl Out {
#[inline(always)]
pub fn clear(&mut self) {
self.data.clear();
}
}

/// Whether `u` may be written as a link or image target: a relative path, a fragment, or an
/// `http`, `https` or `mailto` URL. Case is ignored and leading whitespace plus embedded C0/DEL
/// control bytes are skipped, so `j\tava\nscript:`, `java\x00script:` and `java\x7fscript:`
/// are refused too.
pub(crate) fn safe_url_bytes(u: &[u8]) -> bool {
let n: u64 = u.len() as u64;
if n == 0 {
return true;
}
let b0: u8 = u[0];
if b0 == b'/' || b0 == 35 || b0 == 63 {
return true;
}
if n >= 8 && load_u64_le(u, 0) == 0x2f2f_3a73_7074_7468 {
return true;
}
if n >= 7 && load_u32_le(u, 0) == 0x7074_7468 && u[4] == b':' && u[5] == b'/' && u[6] == b'/' {
return true;
}
if n >= 7 && load_u32_le(u, 0) == 0x6c69_616d && u[4] == b't' && u[5] == b'o' && u[6] == b':' {
return true;
}
let mut i: u64 = 0;
while i < n && (u[i as usize] <= 32 || u[i as usize] == 127) {
i = i.wrapping_add(1);
}
let mut acc: u64 = 0;
let mut slen: u64 = 0;
let mut too_long: bool = false;
let mut first: bool = true;
while i < n {
let b: u8 = u[i as usize];
if b == b':' {
if too_long {
return false;
}
return (slen == 4 && acc == 0x6874_7470) || (slen == 5 && acc == 0x6874_7470_73) || (slen == 6 && acc == 0x6d61_696c_746f);
}
if b == b'/' || b == 63 || b == 35 {
return true;
}
if b < b' ' || b == 127 {
i = i.wrapping_add(1);
continue;
}
let ok: bool = if first {
b.is_ascii_alphabetic()
} else {
rt::text::is_ascii_alnum(b) || b == b'+' || b == b'-' || b == b'.'
};
if !ok {
return true;
}
if slen < 6 {
acc = (acc << 8u64) | b.to_ascii_lowercase() as u64;
slen = slen.wrapping_add(1);
} else {
too_long = true;
}
first = false;
i = i.wrapping_add(1);
}
true
}

/// Writes ` id="<slug>"` directly into `o` when `s` yields a non-empty slug, staging short
/// headings on the stack so no per-byte push call runs.
pub(crate) fn write_slug_attr(o: &mut Out, s: &[u8]) {
let n: u64 = s.len() as u64;
if n <= 122 {
let mut buf: [u8; 128] = [0u8; 128];
buf[0] = b' ';
buf[1] = b'i';
buf[2] = b'd';
buf[3] = b'=';
buf[4] = b'"';
let mut pos: u64 = 5;
let mut dash: bool = false;
for i in 0..n {
let b: u8 = s[i as usize];
let lo: u8 = b | 32;
if lo.wrapping_sub(97) <= 25 || b.wrapping_sub(48) <= 9 {
buf[pos as usize] = if b.wrapping_sub(48) <= 9 {
b
} else {
lo
};
pos = pos.wrapping_add(1);
dash = false;
} else if b == b'_' {
buf[pos as usize] = 95;
pos = pos.wrapping_add(1);
dash = false;
} else if (b == b' ' || b == b'-' || b == b'\t' || b == b'\n') && pos > 5 && !dash {
buf[pos as usize] = 45;
pos = pos.wrapping_add(1);
dash = true;
}
}
if pos > 5 && buf[pos.wrapping_sub(1) as usize] == b'-' {
pos = pos.wrapping_sub(1);
}
if pos > 5 {
buf[pos as usize] = b'"';
out_bytes(o, &buf[..pos.wrapping_add(1) as usize]);
}
return;
}
let mark: u64 = out_len(o);
out_bytes(o, b" id=\"");
let start: u64 = out_len(o);
let mut dash: bool = false;
for &b in s.iter() {
if rt::text::is_ascii_alnum(b) {
out_byte(o, b.to_ascii_lowercase());
dash = false;
} else if b == b'_' {
out_byte(o, 95);
dash = false;
} else if (b == b' ' || b == b'-' || b == b'\t' || b == b'\n') && out_len(o) > start && !dash {
out_byte(o, 45);
dash = true;
}
}
if out_len(o) > start && { let i = out_len(o).wrapping_sub(1); out_byte_at(o, i) } == b'-' {
{ let item_19__ = out_len(o).wrapping_sub(1); out_truncate(o, item_19__) };
}
if out_len(o) == start {
out_truncate(o, mark);
} else {
out_byte(o, 34);
}
}

pub(crate) fn safe_url(u: &str) -> bool {
safe_url_bytes(u.as_bytes())
}

pub(crate) fn slug(s: &str) -> Str {
let mut o: Out = Out::new(s.len() as u64 + 6);
write_slug_attr(&mut o, s.as_bytes());
if out_len(&o) > 6 {
rt::text::from_utf8_lossy(out_view_range(&o, 5, out_len(&o) - 1))
} else {
Str::new()
}
}
