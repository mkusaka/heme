//! `apps/bsort/key.blood`.
use crate::*;

// GNU `sort` (`LC_ALL=C`) key extraction and text comparison, byte for byte: the half of
// `bsort` that decides which bytes a key covers and how `-d`, `-i` and `-f` read them.
//
// A record is `data[line_off .. line_off + line_len]`, with `line_len` excluding the record's
// terminator, so `'\n'` only occurs inside a `-z` record, where GNU still counts it among the
// blanks. Every span is half-open and clamped to the record, matching `sort.c`'s
// `begfield`/`limfield`.
/// Always-inline ASCII digit check (avoids out-of-line `std.text.is_ascii_*` calls).
#[inline(always)]
pub(crate) const fn key_is_digit(b: u8) -> bool {
b.wrapping_sub(b'0') <= 9
}

/// Always-inline ASCII letter check (avoids out-of-line `std.text.is_ascii_upper`).
#[inline(always)]
pub(crate) const fn key_is_alpha(b: u8) -> bool {
(b | 32).wrapping_sub(b'a') <= 25
}

/// Always-inline ASCII alphanumeric check.
#[inline(always)]
pub(crate) const fn key_is_alnum(b: u8) -> bool {
b.wrapping_sub(b'0') <= 9 || (b | 32).wrapping_sub(b'a') <= 25
}

/// Always-inline ASCII uppercase fold.
#[inline(always)]
pub(crate) const fn key_to_upper(b: u8) -> u8 {
if b.wrapping_sub(b'a') <= 25 {
b.wrapping_sub(32)
} else {
b
}
}

/// Always-inline ASCII whitespace check matching `std.bytes.is_space` (`' '`, `'\t'..'\r'`).
#[inline(always)]
pub(crate) fn key_is_space(b: u8) -> bool {
b == b' ' || b.wrapping_sub(9) <= 4
}

/// SWAR check whether all 8 bytes of `w` are printable ASCII (`32..=126`).
#[inline(always)]
pub(crate) fn key_is_all_print_u64(w: u64) -> bool {
if (w & 0x8080_8080_8080_8080) != 0 {
return false;
}
let lt32: u64 = w.wrapping_sub(0x2020_2020_2020_2020) & 0x8080_8080_8080_8080;
let eq127: u64 = w.wrapping_add(0x0101_0101_0101_0101) & 0x8080_8080_8080_8080;
(lt32 | eq127) == 0
}

/// GNU's blank class: space, TAB and newline. ``\v``, ``\f`` and ``\r`` are not blank.
#[inline(always)]
pub(crate) const fn key_is_blank(b: u8) -> bool {
b == b' ' || b == b'\t' || b == b'\n'
}

/// `-d`'s byte class: blanks, ASCII digits, and uppercase and lowercase letters.
#[inline(always)]
pub(crate) const fn key_is_dict(b: u8) -> bool {
key_is_blank(b) || key_is_alnum(b)
}

/// `-i`'s printable class: ASCII 32 through 126 inclusive.
#[inline(always)]
pub(crate) const fn key_is_print(b: u8) -> bool {
b.wrapping_sub(32) <= 94
}

/// Builds a 256-byte filter/fold lookup table (0 = dropped byte, 1..255 = kept byte;
/// NUL is always dropped by both `-d` and `-i`). `kind`: 0=dict, 1=dict+fold, 2=print, 3=print+fold.
pub(crate) const fn key_build_filter_lut(kind: u8) -> [u8; 256] {
let mut lut: [u8; 256] = [0u8; 256];
let dict: bool = kind == 0 || kind == 1;
let fold: bool = kind == 1 || kind == 3;
let mut i_next__: u64 = 0u64;
while i_next__ < 256 {
let i = i_next__;
i_next__ += 1;

let b: u8 = i as u8;
let keep: bool = if dict {
key_is_dict(b)
} else {
key_is_print(b)
};
if keep {
lut[i as usize] = if fold {
key_to_upper(b)
} else {
b
};
}
}
lut
}

pub(crate) const KEY_LUT_DICT: [u8; 256] = key_build_filter_lut(0);

pub(crate) const KEY_LUT_DICT_FOLD: [u8; 256] = key_build_filter_lut(1);

pub(crate) const KEY_LUT_PRINT: [u8; 256] = key_build_filter_lut(2);

pub(crate) const KEY_LUT_PRINT_FOLD: [u8; 256] = key_build_filter_lut(3);

/// Inline fast scan for `sep` in `data[pos..eol]`, returning `eol` when absent.
/// Uses 32-byte SIMD or 16-byte SIMD / 8-byte SWAR for typical short fields to avoid the
/// out-of-line `std.bytes.find_byte` call and contract-blame stack overhead, deferring long runs.
#[inline]
pub(crate) fn key_find_sep(data: &[u8], pos: u64, eol: u64, sep: u8) -> u64 {
let rem: u64 = eol.wrapping_sub(pos);
if rem >= 32 {
let m: u32 = U8x32::load(data, pos as usize).eq(U8x32::splat(sep)).bitmask();
if m != 0 {
return pos.wrapping_add(m.trailing_zeros() as u32 as u64);
}
if rem == 32 {
return eol;
}
return rt::bytes::find_byte(data, pos.wrapping_add(32), eol, sep);
}
if rem >= 16 {
let m: u32 = U8x16::load(data, pos as usize).eq(U8x16::splat(sep)).bitmask();
if m != 0 {
return pos.wrapping_add(m.trailing_zeros() as u32 as u64);
}
let mut at: u64 = pos.wrapping_add(16);
if eol.wrapping_sub(at) >= 8 {
let pat: u64 = (sep as u64).wrapping_mul(0x0101_0101_0101_0101);
let x: u64 = load_u64_le(data, at) ^ pat;
let wm: u64 = x.wrapping_sub(0x0101_0101_0101_0101) & (x ^ u64::MAX) & 0x8080_8080_8080_8080;
if wm != 0 {
return at.wrapping_add((wm.trailing_zeros() as u64 >> 3u64));
}
at = at.wrapping_add(8);
}
while at < eol {
if data[at as usize] == sep {
return at;
}
at = at.wrapping_add(1);
}
return eol;
}
let mut at: u64 = pos;
if rem >= 8 {
let pat: u64 = (sep as u64).wrapping_mul(0x0101_0101_0101_0101);
let x: u64 = load_u64_le(data, at) ^ pat;
let wm: u64 = x.wrapping_sub(0x0101_0101_0101_0101) & (x ^ u64::MAX) & 0x8080_8080_8080_8080;
if wm != 0 {
return at.wrapping_add((wm.trailing_zeros() as u64 >> 3u64));
}
at = at.wrapping_add(8);
}
while at < eol {
if data[at as usize] == sep {
return at;
}
at = at.wrapping_add(1);
}
eol
}

/// `pos` advanced past `count` separators, stopping at `eol`: a separator ends its field and is
/// never part of one, so each step lands just past the `sep` it found.
#[inline(always)]
pub(crate) fn key_skip_seps(data: &[u8], pos: u64, eol: u64, count: u64, sep: u8) -> u64 {
let mut at: u64 = pos;
let mut left: u64 = count;
while left > 0 && at < eol {
let found: u64 = key_find_sep(data, at, eol, sep);
at = if found < eol {
found + 1
} else {
eol
};
left -= 1;
}
at
}

/// `pos` advanced past `count` blank-separated fields: each field is a run of blanks and then a run
/// of non-blanks, stopped at `eol` the way GNU's `begfield` stops at the record's terminator.
#[inline(always)]
pub(crate) fn key_skip_blank_fields(data: &[u8], pos: u64, eol: u64, count: u64) -> u64 {
let mut at: u64 = pos;
let mut left: u64 = count;
while left > 0 && at < eol {
while at < eol && key_is_blank(data[at as usize]) {
at += 1;
}
while at < eol && !key_is_blank(data[at as usize]) {
at += 1;
}
left -= 1;
}
at
}

/// `pos` advanced past `count` fields, by separator when `sep` (`-t`) is set else by blanks.
#[inline(always)]
pub(crate) fn key_skip_fields(data: &[u8], pos: u64, eol: u64, count: u64, sep: Option<u8>) -> u64 {
match sep {
Some(s) => key_skip_seps(data, pos, eol, count, s),
None => key_skip_blank_fields(data, pos, eol, count),
}
}

/// A single separator-delimited field whose whole content is the key: the radix planner and
/// comparator share this shape so both can skip the general field scanner.
#[inline]
pub(crate) fn key_simple_sep_field(spec: KeySpec, sep: Option<u8>) -> bool {
matches!(sep, Some(_)) && spec.start_field > 0 && spec.start_field == spec.end_field && spec.start_char <= 1 && spec.end_char == 0 && !spec.flags.ignore_blanks_start
}

/// The byte range `spec` selects in one record, half-open `[lo, hi)`, clamped to the record.
///
/// `start_char`/`end_char` are 1-based byte offsets (0 means unset). A start offset moves past the
/// record's end to `eol`; an end offset counts from the start of its field and is clamped to `eol`
/// but not to the field, exactly like GNU. An end before the start yields an empty key at the
/// start, which GNU reports with "no match for key".
pub(crate) fn key_extract(data: &[u8], line_off: u64, line_len: u64, spec: KeySpec, sep: Option<u8>) -> Span {
if let Some(s) = sep && key_simple_sep_field(spec, sep) {
return key_extract_sep_field(data, line_off, line_len, spec.start_field, s);
}
if key_simple_blank_field(spec, sep) {
return key_extract_blank_field(data, line_off, line_len, spec.start_field, spec.flags.ignore_blanks_start);
}
let eol: u64 = line_off + line_len;
let skip: u64 = if spec.start_field > 0 {
spec.start_field - 1
} else {
0
};
let field_at: u64 = key_skip_fields(data, line_off, eol, skip, sep);
let mut stripped: u64 = field_at;
if spec.flags.ignore_blanks_start {
while stripped < eol && key_is_blank(data[stripped as usize]) {
stripped += 1;
}
}
let c_off: u64 = if spec.start_char > 0 {
spec.start_char - 1
} else {
0
};
let start: u64 = if c_off < eol - stripped {
stripped + c_off
} else {
eol
};
let end: u64 = if spec.end_field == 0 {
eol
} else if spec.end_char == 0 {
// Continue from the start field's position when the end follows it, instead of
// rescanning every earlier field from the record start.
match sep {
Some(s) => {
let field_start: u64 = if spec.end_field > skip {
key_skip_seps(data, field_at, eol, spec.end_field - 1 - skip, s)
} else {
key_skip_seps(data, line_off, eol, spec.end_field - 1, s)
};
key_find_sep(data, field_start, eol, s)
},
None => {
if spec.end_field >= skip {
key_skip_blank_fields(data, field_at, eol, spec.end_field - skip)
} else {
key_skip_blank_fields(data, line_off, eol, spec.end_field)
}
},
}
} else {
let mut epos: u64 = key_skip_fields(data, line_off, eol, spec.end_field - 1, sep);
if spec.flags.ignore_blanks_end {
while epos < eol && key_is_blank(data[epos as usize]) {
epos += 1;
}
}
if spec.end_char < eol - epos {
epos + spec.end_char
} else {
eol
}
};
if end < start {
Span { lo: start, hi: start }
} else {
Span { lo: start, hi: end }
}
}

/// Whether `spec` selects one whole blank-separated field (no `-t`, no char offsets).
#[inline(always)]
pub(crate) fn key_simple_blank_field(spec: KeySpec, sep: Option<u8>) -> bool {
matches!(sep, None) && spec.start_field > 0 && spec.start_field == spec.end_field && spec.start_char <= 1 && spec.end_char == 0
}

/// Cold scalar fallback for `key_extract_blank_field`.
#[cold]
pub(crate) fn key_extract_blank_slow(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, skip_blanks: bool) -> Span {
let n: u64 = data.len() as u64;
if line_off > n || line_len > n.wrapping_sub(line_off) || line_len == 0 {
return Span { lo: line_off, hi: line_off };
}
let eol: u64 = line_off.wrapping_add(line_len);
let skip: u64 = if field_1based > 0 {
field_1based.wrapping_sub(1)
} else {
0
};
let field_at: u64 = key_skip_blank_fields(data, line_off, eol, skip);
let mut lo: u64 = field_at;
if skip_blanks {
while lo < eol && key_is_blank(data[lo as usize]) {
lo = lo.wrapping_add(1);
}
}
let hi: u64 = key_skip_blank_fields(data, field_at, eol, 1);
if hi < lo {
Span { lo, hi: lo }
} else {
Span { lo, hi }
}
}

/// Compact branch-reduced decoder for field `field_1based` (1..=4) from a 32-byte blank bitmask
/// using `tzcnt` edge stepping. Returns `None` when a `line_len >= 32` record reaches byte 32.
#[inline(always)]
pub(crate) fn key_blank_mask_decode(line_off: u64, line_len: u64, field_1based: u64, skip_blanks: bool, bm: u32) -> Option<Span> {
if line_len > u64::MAX.wrapping_sub(line_off) || field_1based > 4 {
return None;
}
let short_rec: bool = line_len < 32;
let limit: u32 = if short_rec {
line_len as u32
} else {
32
};
let eol: u64 = line_off.wrapping_add(line_len);
let nbm: u32 = bm ^ 0xFFFF_FFFF;
let mut p: u32 = 0;
let mut left: u64 = if field_1based > 0 {
field_1based.wrapping_sub(1)
} else {
0
};
while left > 0 && p < limit {
p = (nbm & 0xFFFF_FFFFu32.wrapping_shl(p)).trailing_zeros() as u32;
if p >= limit {
break;
}
p = (bm & 0xFFFF_FFFFu32.wrapping_shl(p)).trailing_zeros() as u32;
left = left.wrapping_sub(1);
}
if p >= limit {
return if short_rec {
Some(Span { lo: eol, hi: eol })
} else {
None
};
}
let q: u32 = (nbm & 0xFFFF_FFFFu32.wrapping_shl(p)).trailing_zeros() as u32;
let lo_p: u32 = if skip_blanks {
q
} else {
p
};
if q >= limit {
return if short_rec {
let clo: u32 = if lo_p > limit {
limit
} else {
lo_p
};
Some(Span { lo: line_off.wrapping_add(clo as u64), hi: eol })
} else {
None
};
}
let hi_p: u32 = (bm & 0xFFFF_FFFFu32.wrapping_shl(q)).trailing_zeros() as u32;
if hi_p < limit {
Some(Span { lo: line_off.wrapping_add(lo_p as u64), hi: line_off.wrapping_add(hi_p as u64) })
} else if short_rec {
Some(Span { lo: line_off.wrapping_add(lo_p as u64), hi: eol })
} else {
None
}
}

/// Field `field_1based` of a blank-separated record using a 32-byte SIMD blank bitmask when
/// the field terminates within the leading 32 bytes and `field_1based <= 4`.
#[inline(always)]
pub(crate) fn key_extract_blank_field(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, skip_blanks: bool) -> Span {
let n: u64 = data.len() as u64;
if line_off > n || line_len > n.wrapping_sub(line_off) || line_len == 0 {
return Span { lo: line_off, hi: line_off };
}
if n >= 32 && line_off <= n.wrapping_sub(32) && field_1based <= 4 {
let v: U8x32 = U8x32::load(data, line_off as usize);
let bm: u32 = (v.eq(U8x32::splat(b' ')) | v.eq(U8x32::splat(b'\t')) | v.eq(U8x32::splat(b'\n'))).bitmask();
if let Some(sp) = key_blank_mask_decode(line_off, line_len, field_1based, skip_blanks, bm) {
return sp;
}
}
key_extract_blank_slow(data, line_off, line_len, field_1based, skip_blanks)
}

/// Decodes field `field_1based` (1..=4) of a blank-separated record from a precomputed 32-byte
/// blank bitmask (bit 32 set marks a valid 32-byte load at `line_off`), avoiding a redundant SIMD load.
#[inline(always)]
pub(crate) fn key_blank_from_mask(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, skip_blanks: bool, tagged_mask: u64) -> Span {
let n: u64 = data.len() as u64;
if line_off > n || line_len > n.wrapping_sub(line_off) || line_len == 0 {
return Span { lo: line_off, hi: line_off };
}
if tagged_mask != 0 && field_1based <= 4 {
if let Some(sp) = key_blank_mask_decode(line_off, line_len, field_1based, skip_blanks, tagged_mask as u32) {
return sp;
}
}
key_extract_blank_slow(data, line_off, line_len, field_1based, skip_blanks)
}

/// Decodes field `field_1based` (1..=4) from a 32-byte separator bitmask loaded at `line_off`.
/// Returns `None` when `field_1based > 4`, `line_off + line_len` overflows, or a `line_len >= 32`
/// record's target field reaches or passes byte 32.
#[inline(always)]
pub(crate) fn key_sep_mask_decode(line_off: u64, line_len: u64, field_1based: u64, m_raw: u32) -> Option<Span> {
if line_len > u64::MAX.wrapping_sub(line_off) {
return None;
}
if line_len == 0 {
return Some(Span { lo: line_off, hi: line_off });
}
let short_rec: bool = line_len < 32;
let m: u32 = if short_rec {
m_raw & 1u32.wrapping_shl(line_len as u32).wrapping_sub(1)
} else {
m_raw
};
let eol: u64 = line_off.wrapping_add(line_len);
if field_1based <= 1 {
if m != 0 {
return Some(Span { lo: line_off, hi: line_off.wrapping_add(m.trailing_zeros() as u32 as u64) });
}
return if short_rec {
Some(Span { lo: line_off, hi: eol })
} else {
None
};
}
if field_1based == 2 {
if m == 0 {
return if short_rec {
Some(Span { lo: eol, hi: eol })
} else {
None
};
}
let lo: u64 = line_off.wrapping_add(m.trailing_zeros() as u32 as u64).wrapping_add(1);
let m2: u32 = m & m.wrapping_sub(1);
if m2 != 0 {
return Some(Span { lo, hi: line_off.wrapping_add(m2.trailing_zeros() as u32 as u64) });
}
return if short_rec {
Some(Span { lo, hi: eol })
} else {
None
};
}
if field_1based == 3 {
let m1: u32 = m & m.wrapping_sub(1);
if m1 == 0 {
return if short_rec {
Some(Span { lo: eol, hi: eol })
} else {
None
};
}
let lo: u64 = line_off.wrapping_add(m1.trailing_zeros() as u32 as u64).wrapping_add(1);
let m2: u32 = m1 & m1.wrapping_sub(1);
if m2 != 0 {
return Some(Span { lo, hi: line_off.wrapping_add(m2.trailing_zeros() as u32 as u64) });
}
return if short_rec {
Some(Span { lo, hi: eol })
} else {
None
};
}
if field_1based == 4 {
let m1: u32 = m & m.wrapping_sub(1);
let m2: u32 = m1 & m1.wrapping_sub(1);
if m2 == 0 {
return if short_rec {
Some(Span { lo: eol, hi: eol })
} else {
None
};
}
let lo: u64 = line_off.wrapping_add(m2.trailing_zeros() as u32 as u64).wrapping_add(1);
let m3: u32 = m2 & m2.wrapping_sub(1);
if m3 != 0 {
return Some(Span { lo, hi: line_off.wrapping_add(m3.trailing_zeros() as u32 as u64) });
}
return if short_rec {
Some(Span { lo, hi: eol })
} else {
None
};
}
None
}

/// Cold fallback for `key_extract_sep_field` and `key_sep_from_mask` when fewer than 32 bytes
/// remain in `data`, the field reaches past byte 31, or `field_1based >= 5`.
#[cold]
pub(crate) fn key_extract_sep_slow(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, sep: u8) -> Span {
let n: u64 = data.len() as u64;
if line_off > n || line_len > n.wrapping_sub(line_off) {
return Span { lo: line_off, hi: line_off };
}
let eol: u64 = line_off.wrapping_add(line_len);
let skip: u64 = if field_1based > 0 {
field_1based.wrapping_sub(1)
} else {
0
};
let lo: u64 = key_skip_seps(data, line_off, eol, skip, sep);
if lo >= eol {
Span { lo: eol, hi: eol }
} else {
Span { lo, hi: key_find_sep(data, lo, eol, sep) }
}
}

/// Field `field_1based` of a `-t SEP` record, half-open `[lo, hi)`, for the radix paths that only
/// need one field's bytes (`-t, -k2,2n`, `-t, -k3,3`). A field past the record is empty at `eol`.
/// Always-inline 32-byte SIMD probe for fields 1..=4 (including records shorter than 32 bytes
/// when at least 32 bytes remain in `data`) so callers hoist `vpbroadcastb` and avoid `vzeroupper`.
#[inline(always)]
pub(crate) fn key_extract_sep_field(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, sep: u8) -> Span {
let n: u64 = data.len() as u64;
if n >= 32 && line_off <= n.wrapping_sub(32) && line_len <= n.wrapping_sub(line_off) {
let m: u32 = U8x32::load(data, line_off as usize).eq(U8x32::splat(sep)).bitmask();
if let Some(sp) = key_sep_mask_decode(line_off, line_len, field_1based, m) {
return sp;
}
}
key_extract_sep_slow(data, line_off, line_len, field_1based, sep)
}

/// Decodes field `field_1based` (1..=4) from a precomputed 32-byte separator bitmask
/// (with bit 32 set to indicate a valid 32-byte load at `line_off`), avoiding a redundant SIMD load.
#[inline(always)]
pub(crate) fn key_sep_from_mask(data: &[u8], line_off: u64, line_len: u64, field_1based: u64, sep: u8, tagged_mask: u64) -> Span {
let n: u64 = data.len() as u64;
if tagged_mask != 0 && line_off <= n && line_len <= n.wrapping_sub(line_off) {
if let Some(sp) = key_sep_mask_decode(line_off, line_len, field_1based, tagged_mask as u32) {
return sp;
}
}
key_extract_sep_slow(data, line_off, line_len, field_1based, sep)
}

/// Whether `-d` or `-i` drops byte `c` from the compared text.
#[inline]
pub(crate) fn key_ignored(c: u8, flags: KeyFlags) -> bool {
if flags.dictionary {
!key_is_dict(c)
} else if flags.ignore_nonprinting {
!key_is_print(c)
} else {
false
}
}

/// Folds `c` to ASCII uppercase when `-f` (`flags.ignore_case`) is set.
#[inline(always)]
pub(crate) fn key_fold_byte(c: u8, flags: KeyFlags) -> u8 {
if flags.ignore_case {
key_to_upper(c)
} else {
c
}
}

/// Applies `-d`/`-i` filtering and `-f` ASCII case folding to one key byte,
/// returning `None` when the active text filter drops `c`.
#[inline(always)]
pub(crate) fn key_normalize_byte(c: u8, flags: KeyFlags) -> Option<u8> {
if key_ignored(c, flags) {
return None;
}
Some(key_fold_byte(c, flags))
}

/// The first position at or after `from` whose byte the text filters keep.
#[inline]
pub(crate) fn key_skip_ignored(s: &[u8], from: u64, flags: KeyFlags) -> u64 {
let mut i: u64 = from;
while i < s.len() as u64 && key_ignored(s[i as usize], flags) {
i += 1;
}
i
}

/// Compares two key texts with `-d`, `-i` and `-f` applied, allocating nothing: bytes the filters
/// drop are stepped over on both sides before the next kept bytes are folded and compared. Equal
/// here is equal for ordering, so the caller breaks the tie on the whole line.
pub(crate) fn key_cmp_text(a: &[u8], b: &[u8], flags: KeyFlags) -> Ordering {
let mut ia: u64 = 0;
let mut ib: u64 = 0;
loop {
ia = key_skip_ignored(a, ia, flags);
ib = key_skip_ignored(b, ib, flags);
if ia >= a.len() as u64 && ib >= b.len() as u64 {
break Ordering::Equal;
}
if ia >= a.len() as u64 {
break Ordering::Less;
}
if ib >= b.len() as u64 {
break Ordering::Greater;
}
let ca: u8 = key_fold_byte(a[ia as usize], flags);
let cb: u8 = key_fold_byte(b[ib as usize], flags);
if ca != cb {
if ca < cb {
break Ordering::Less;
} else {
break Ordering::Greater;
}
}
ia += 1;
ib += 1;
}
}

/// `s` without its leading blanks, for whole-line `-b` (no `-k` key given). With keys, the
/// extractor has already applied the key's own leading-blank skip.
pub(crate) fn key_skip_leading_blanks(s: &[u8]) -> &[u8] {
let mut i: u64 = 0;
while i < s.len() as u64 && key_is_blank(s[i as usize]) {
i += 1;
}
&s[i as usize..s.len()]
}
