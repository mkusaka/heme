//! `pkg/md/entity.blood`.
use crate::*;

/// Packed decoded character reference in 64 bits: UTF-8 byte `i` sits in bits `i * 8..i * 8 + 8`
/// and the byte length (`1..=6`, or `0` on miss) sits in bits `56..64`.
pub(crate) const ENTITY_LEN_SHIFT: u64 = 56;

#[inline(always)]
pub(crate) fn entity_pack_ascii(b: u8) -> u64 {
1u64.wrapping_shl(ENTITY_LEN_SHIFT as u32) | b as u64
}

/// Packs `len` (`0..=6`) UTF-8 bytes from `buf` into the 64-bit representation.
#[inline(always)]
pub(crate) fn entity_pack_bytes(buf: &[u8], len: u64) -> u64 {
let mut packed: u64 = len.wrapping_shl(ENTITY_LEN_SHIFT as u32);
for i in 0..len {
packed = packed | (buf[i as usize] as u64).wrapping_shl((i << 3) as u32);
}
packed
}

/// Packs a single valid Unicode scalar `cp` as UTF-8 bytes in the 64-bit representation.
pub(crate) fn entity_pack_scalar(cp: u32) -> u64 {
let mut tmp: [u8; 4] = [0u8; 4];
let len = rt::bytes::encode_utf8_at(&mut tmp, 0, cp).unwrap_or(0);
assert!(len > 0);
entity_pack_bytes(&tmp, len)
}

pub(crate) fn entity_lookup_num(bs: &[u8], amp: u64) -> (u64, u64) {
let n: u64 = bs.len() as u64;
let mut k: u64 = amp.wrapping_add(2);
let hex: bool = k < n && (bs[k as usize] == 120 || bs[k as usize] == 88);
if hex {
k = k.wrapping_add(1);
}
let digits_at: u64 = k;
let max_digits: u64 = if hex {
6
} else {
7
};
let base: u8 = if hex {
16
} else {
10
};
let mut v: u64 = 0;
while k < n && k.wrapping_sub(digits_at) < max_digits {
let d: u8 = rt::enc::HEX_VALUES[bs[k as usize] as u64 as usize];
if d >= base {
break;
}
v = v.wrapping_mul(base as u64).wrapping_add(d as u64);
k = k.wrapping_add(1);
}
if k == digits_at || k >= n || bs[k as usize] != b';' {
return (0, 0);
}
let cp: u32 = if v == 0 || v > 0x10_ffff || (v >= 0xd800 && v <= 0xdfff) {
0xfffd
} else {
v as u32
};
(k.wrapping_add(1), entity_pack_scalar(cp))
}

/// Reads the CommonMark §2.5 character reference whose `&` is `bs[amp]`: returns `(next, packed)`
/// where `next` is the offset just past `;` (always `>= 3`), or `(0, 0)` when the bytes there are
/// not a reference. Packed in 16 bytes so callers receive it in registers without SRET.
pub(crate) fn entity_lookup(bs: &[u8], amp: u64) -> (u64, u64) {
let n: u64 = bs.len() as u64;
if amp >= n || n.wrapping_sub(amp) <= 2 || bs[amp as usize] != 38 {
return (0, 0);
}
if bs[amp.wrapping_add(1) as usize] == 35 {
return entity_lookup_num(bs, amp);
}
let st: u64 = amp.wrapping_add(1);
let rem: u64 = n.wrapping_sub(st);
let lim: u64 = if rem <= heme_html::MAX_ENTITY_NAME_LEN {
n
} else {
st.wrapping_add(heme_html::MAX_ENTITY_NAME_LEN)
};
let mut k: u64 = st;
while k < lim && rt::text::is_ascii_alnum(bs[k as usize]) {
k = k.wrapping_add(1);
}
if k == st || k >= n || bs[k as usize] != b';' {
return (0, 0);
}
let nlen: u64 = k.wrapping_sub(st);
let next: u64 = k.wrapping_add(1);
if nlen == 3 && bs[st as usize] == b'a' && bs[st.wrapping_add(1) as usize] == b'm' && bs[st.wrapping_add(2) as usize] == b'p' {
return (next, entity_pack_ascii(38));
}
if nlen == 2 && bs[st.wrapping_add(1) as usize] == b't' {
if bs[st as usize] == b'l' {
return (next, entity_pack_ascii(60));
}
if bs[st as usize] == b'g' {
return (next, entity_pack_ascii(62));
}
}
if nlen == 4 {
let w: u32 = load_u32_le(bs, st);
if w == 0x746f_7571 {
return (next, entity_pack_ascii(34));
}
if w == 0x736f_7061 {
return (next, entity_pack_ascii(39));
}
if w == 0x7073_626e {
return (next, entity_pack_scalar(160));
}
}
let mut tmp: [u8; 6] = [0u8; 6];
assert_eq!(tmp.len() as u64, heme_html::MAX_ENTITY_UTF8_LEN);
let len = heme_html::named_entity_into(&bs[st as usize..k as usize], &mut tmp);
if len == 0 {
return (0, 0);
}
(next, entity_pack_bytes(&tmp, len))
}

/// Writes `packed`'s UTF-8 into `dst` and returns its length; `dst` needs 6 bytes.
pub(crate) fn entity_put(dst: &mut [u8], packed: u64) -> u64 {
let len = packed.wrapping_shr(ENTITY_LEN_SHIFT as u32);
assert!(len <= heme_html::MAX_ENTITY_UTF8_LEN);
assert!(len <= dst.len() as u64);
for i in 0..len {
dst[i as usize] = packed.wrapping_shr((i << 3) as u32) as u8;
}
len
}

/// Appends `packed`'s UTF-8 bytes to `dst` via a 6-byte stack buffer.
pub(crate) fn entity_push_slow(dst: &mut Vec<u8>, packed: u64) {
let mut tmp: [u8; 6] = [0u8; 6];
let len = entity_put(&mut tmp, packed);
dst.extend_from_slice(&tmp[..len as usize]);
}

#[inline(always)]
pub(crate) fn entity_push(dst: &mut Vec<u8>, packed: u64) {
if packed.wrapping_shr(ENTITY_LEN_SHIFT as u32) == 1 {
dst.push(packed as u8);
return;
}
entity_push_slow(dst, packed);
}
