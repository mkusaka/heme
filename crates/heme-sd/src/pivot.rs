//! `apps/blood-sd/pivot.blood`.
use crate::*;

#[inline]
pub(crate) fn push_pivot_parts(out: &mut Bytes, parts: &Vec<CapPart>, data: &[u8], lo: u64, p: u64, hi: u64) {
for part in parts.iter() {
match part {
CapPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
CapPart::Group(idx) => {
if *idx == 0 {
rt::push_bytes(out, &data[lo as usize..hi as usize]);
} else if *idx == 1 && p >= lo && p <= hi {
rt::push_bytes(out, &data[lo as usize..p as usize]);
} else if *idx == 2 && p < hi {
rt::push_bytes(out, &data[(p + 1) as usize..hi as usize]);
}
},
}
}
}

/// In-place single-byte pivot swap for `([L]+)P([R]+)` -> `$1<rb>$2` over `input[0..limit]`.
/// When `L` and `R` are disjoint (e.g. `[a-z]+` and `[0-9]+`), neither side needs scanning.
pub(crate) fn patch_pivot_byte_in_place(input: &mut Bytes, limit: u64, l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, rb: u8, max_repl: u64) -> u64 {
if limit < 3 || limit > input.len() as u64 {
return 0;
}
let first: u64 = rt::bytes::find_byte(input, 0, limit, pivot);
if first >= limit {
return 0;
}
let dst = &mut input[..limit as usize];
let disjoint: bool = (l_lo & r_lo) == 0 && (l_hi & r_hi) == 0;
let mut cnt: u64 = 0;
let mut floor: u64 = 0;
let mut at: u64 = first;
let last_valid: u64 = limit.wrapping_sub(1);
if max_repl == 0 {
if limit >= 64 {
let lim64: u64 = limit.wrapping_sub(64);
while at <= lim64 {
let mut mask: u64 = rt::bytes::mask64(dst, at, pivot);
while mask != 0 {
let p: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if p > floor && p < last_valid && ascii_bits_has(l_lo, l_hi, dst[p.wrapping_sub(1) as usize]) && ascii_bits_has(r_lo, r_hi, dst[p.wrapping_add(1) as usize]) {
dst[p as usize] = rb;
cnt = cnt.wrapping_add(1);
if !disjoint {
let mut hi: u64 = p.wrapping_add(2);
while hi < limit && ascii_bits_has(r_lo, r_hi, dst[hi as usize]) {
hi = hi.wrapping_add(1);
}
floor = hi;
}
}
}
at = at.wrapping_add(64);
}
}
while at < last_valid {
if dst[at as usize] == pivot && at > floor && ascii_bits_has(l_lo, l_hi, dst[at.wrapping_sub(1) as usize]) && ascii_bits_has(r_lo, r_hi, dst[at.wrapping_add(1) as usize]) {
dst[at as usize] = rb;
cnt = cnt.wrapping_add(1);
if !disjoint {
let mut hi: u64 = at.wrapping_add(2);
while hi < limit && ascii_bits_has(r_lo, r_hi, dst[hi as usize]) {
hi = hi.wrapping_add(1);
}
floor = hi;
at = hi;
continue;
}
}
at = at.wrapping_add(1);
}
return cnt;
}
let mut scan: u64 = first;
while scan < last_valid && cnt < max_repl {
let p: u64 = if scan == first {
first
} else {
rt::bytes::find_byte(dst, scan, last_valid, pivot)
};
if p >= last_valid {
break;
}
if p > floor && ascii_bits_has(l_lo, l_hi, dst[p.wrapping_sub(1) as usize]) && ascii_bits_has(r_lo, r_hi, dst[p.wrapping_add(1) as usize]) {
dst[p as usize] = rb;
cnt = cnt.wrapping_add(1);
if !disjoint {
let mut hi: u64 = p.wrapping_add(2);
while hi < limit && ascii_bits_has(r_lo, r_hi, dst[hi as usize]) {
hi = hi.wrapping_add(1);
}
floor = hi;
scan = hi;
} else {
scan = p.wrapping_add(2);
}
} else {
scan = p.wrapping_add(1);
}
}
cnt
}

pub(crate) fn fast_pivot_spare_max(parts: &Vec<CapPart>, n: u64) -> Option<u64> {
if n == 0 {
return Some(0);
}
let mut whole_cnt: u64 = 0;
let mut left_cnt: u64 = 0;
let mut right_cnt: u64 = 0;
let mut lit_bytes: u64 = 0;
for part in parts.iter() {
match part {
CapPart::Literal(text) => {
if text.len() as u64 > heme_regex::FAST_SPARE_LIMIT.wrapping_sub(lit_bytes) {
return None;
}
lit_bytes = lit_bytes.wrapping_add(text.len() as u64);
},
CapPart::Group(idx) => {
if *idx == 0 {
whole_cnt = whole_cnt.wrapping_add(1);
} else if *idx == 1 {
left_cnt = left_cnt.wrapping_add(1);
} else if *idx == 2 {
right_cnt = right_cnt.wrapping_add(1);
}
},
}
}
if whole_cnt == 0 && left_cnt <= 1 && right_cnt <= 1 && lit_bytes <= 1 {
return if n <= heme_regex::FAST_SPARE_LIMIT {
Some(n)
} else {
None
};
}
let cap_lim = heme_regex::fast_lit_spare_cap_lim(n);
let side_max: u64 = if left_cnt > right_cnt {
left_cnt
} else {
right_cnt
};
let mult: u64 = whole_cnt.wrapping_add(side_max);
let eff: u64 = if mult > 1 {
mult
} else {
1
};
if eff > cap_lim / n {
return None;
}
let base: u64 = eff.wrapping_mul(n);
let max_m: u64 = n / 3;
if max_m == 0 || lit_bytes == 0 {
return if base <= cap_lim {
Some(base)
} else {
None
};
}
if base > cap_lim || lit_bytes > cap_lim.wrapping_sub(base) / max_m {
None
} else {
Some(base.wrapping_add(max_m.wrapping_mul(lit_bytes)))
}
}

#[inline(always)]
pub(crate) fn fast_pivot_emit_dst(parts: &Vec<CapPart>, data: &[u8], lo: u64, p: u64, hi: u64, wp_in: u64, dst: &mut [u8]) -> u64 {
let mut wp: u64 = wp_in;
let mut i: u64 = 0;
let n: u64 = parts.len() as u64;
while i < n {
match &parts[i as usize] {
CapPart::Literal(text) => {
if text.len() == 1 && wp < dst.len() as u64 {
dst[wp as usize] = text.as_bytes()[0];
wp = wp.wrapping_add(1);
} else {
wp = write_slice32(dst, wp, text.as_bytes(), 0, text.len() as u64);
}
},
CapPart::Group(idx) => {
if *idx == 1 {
wp = write_slice32(dst, wp, data, lo, p.wrapping_sub(lo));
} else if *idx == 2 {
wp = write_slice32(dst, wp, data, p.wrapping_add(1), hi.wrapping_sub(p.wrapping_add(1)));
} else if *idx == 0 {
wp = write_slice32(dst, wp, data, lo, hi.wrapping_sub(lo));
}
},
}
i = i.wrapping_add(1);
}
wp
}

pub(crate) fn fast_pivot_replace_dst(data: &[u8], first_p: u64, l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, parts: &Vec<CapPart>, dst: &mut [u8]) -> (u64, u64) {
let n: u64 = data.len() as u64;
let last_valid: u64 = n.wrapping_sub(1);
let mut emit_pos: u64 = 0;
let mut floor: u64 = 0;
let mut cnt: u64 = 0;
let mut wp: u64 = 0;
let mut at: u64 = first_p;
if n >= 64 {
let lim64: u64 = n.wrapping_sub(64);
while at <= lim64 {
let mut mask: u64 = rt::bytes::mask64(data, at, pivot);
while mask != 0 {
let p: u64 = at.wrapping_add(mask.trailing_zeros() as u64);
mask = rt::u64_::clear_lowest(mask);
if p <= floor || p >= last_valid {
continue;
}
if !ascii_bits_has(l_lo, l_hi, data[p.wrapping_sub(1) as usize]) || !ascii_bits_has(r_lo, r_hi, data[p.wrapping_add(1) as usize]) {
continue;
}
let mut lo: u64 = p.wrapping_sub(1);
while lo > floor && ascii_bits_has(l_lo, l_hi, data[lo.wrapping_sub(1) as usize]) {
lo = lo.wrapping_sub(1);
}
let mut hi: u64 = p.wrapping_add(2);
while hi < n && ascii_bits_has(r_lo, r_hi, data[hi as usize]) {
hi = hi.wrapping_add(1);
}
wp = write_slice32(dst, wp, data, emit_pos, lo.wrapping_sub(emit_pos));
wp = fast_pivot_emit_dst(parts, data, lo, p, hi, wp, dst);
emit_pos = hi;
floor = hi;
cnt = cnt.wrapping_add(1);
}
at = at.wrapping_add(64);
}
}
while at < last_valid {
if data[at as usize] == pivot && at > floor && ascii_bits_has(l_lo, l_hi, data[at.wrapping_sub(1) as usize]) && ascii_bits_has(r_lo, r_hi, data[at.wrapping_add(1) as usize]) {
let p: u64 = at;
let mut lo: u64 = p.wrapping_sub(1);
while lo > floor && ascii_bits_has(l_lo, l_hi, data[lo.wrapping_sub(1) as usize]) {
lo = lo.wrapping_sub(1);
}
let mut hi: u64 = p.wrapping_add(2);
while hi < n && ascii_bits_has(r_lo, r_hi, data[hi as usize]) {
hi = hi.wrapping_add(1);
}
wp = write_slice32(dst, wp, data, emit_pos, lo.wrapping_sub(emit_pos));
wp = fast_pivot_emit_dst(parts, data, lo, p, hi, wp, dst);
emit_pos = hi;
floor = hi;
cnt = cnt.wrapping_add(1);
at = hi;
} else {
at = at.wrapping_add(1);
}
}
wp = write_slice32(dst, wp, data, emit_pos, n.wrapping_sub(emit_pos));
(cnt, wp)
}

pub(crate) fn replace_pivot_buf(data: &[u8], l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, parts: &Vec<CapPart>, max_repl: u64, out: &mut Bytes) -> (u64, u64) {
let n: u64 = data.len() as u64;
if n < 3 {
return (0, 0);
}
let last_valid: u64 = n.wrapping_sub(1);
let mut scan: u64 = 1;
let mut first_p: u64 = n;
while scan < last_valid {
let p: u64 = rt::bytes::find_byte(data, scan, last_valid, pivot);
if p >= last_valid {
return (0, 0);
}
if ascii_bits_has(l_lo, l_hi, data[p.wrapping_sub(1) as usize]) && ascii_bits_has(r_lo, r_hi, data[p.wrapping_add(1) as usize]) {
first_p = p;
break;
}
scan = p.wrapping_add(1);
}
if first_p >= last_valid {
return (0, 0);
}
if max_repl == 0 && let Some(max_add) = fast_pivot_spare_max(parts, n) {
ensure_out_buf(out, max_add);
let dst = &mut out[..];
return fast_pivot_replace_dst(data, first_p, l_lo, l_hi, pivot, r_lo, r_hi, parts, dst);
}
out.clear();
bytes_reserve(out, n);
let mut emit_pos: u64 = 0;
let mut floor: u64 = 0;
let mut cnt: u64 = 0;
let mut cur: u64 = first_p;
while cur < last_valid && (max_repl == 0 || cnt < max_repl) {
let p: u64 = if cur == first_p && cnt == 0 {
first_p
} else {
rt::bytes::find_byte(data, cur, last_valid, pivot)
};
if p >= last_valid {
break;
}
if p <= floor || !ascii_bits_has(l_lo, l_hi, data[p.wrapping_sub(1) as usize]) || !ascii_bits_has(r_lo, r_hi, data[p.wrapping_add(1) as usize]) {
cur = p.wrapping_add(1);
continue;
}
let mut lo: u64 = p.wrapping_sub(1);
while lo > floor && ascii_bits_has(l_lo, l_hi, data[lo.wrapping_sub(1) as usize]) {
lo = lo.wrapping_sub(1);
}
let mut hi: u64 = p.wrapping_add(2);
while hi < n && ascii_bits_has(r_lo, r_hi, data[hi as usize]) {
hi = hi.wrapping_add(1);
}
rt::push_bytes(out, &data[emit_pos as usize..lo as usize]);
push_pivot_parts(out, parts, data, lo, p, hi);
emit_pos = hi;
floor = hi;
cnt = cnt.wrapping_add(1);
cur = hi;
}
if cnt > 0 {
rt::push_bytes(out, &data[emit_pos as usize..n as usize]);
}
(cnt, if cnt > 0 {
out.len() as u64
} else {
0
})
}

pub(crate) fn replace_pivot_into(data: &[u8], l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, parts: &Vec<CapPart>, max_repl: u64, out: &mut Bytes) -> u64 {
let (cnt, written) = replace_pivot_buf(data, l_lo, l_hi, pivot, r_lo, r_hi, parts, max_repl, out);
if cnt > 0 {
out.truncate(written as usize);
}
cnt
}

pub(crate) fn collect_pivot_spans(data: &[u8], l_lo: u64, l_hi: u64, pivot: u8, r_lo: u64, r_hi: u64, max_repl: u64) -> Vec<heme_regex::Span> {
let mut spans: Vec<heme_regex::Span> = Vec::new();
let n: u64 = data.len() as u64;
if n < 3 {
return spans;
}
let last_valid: u64 = n - 1;
let mut floor: u64 = 0;
let mut scan: u64 = 1;
while scan < last_valid && (max_repl == 0 || (spans.len() as u64) < max_repl) {
let p: u64 = rt::bytes::find_byte(data, scan, last_valid, pivot);
if p >= last_valid {
break;
}
if p <= floor || !ascii_bits_has(l_lo, l_hi, data[(p - 1) as usize]) || !ascii_bits_has(r_lo, r_hi, data[(p + 1) as usize]) {
scan = p + 1;
continue;
}
let mut lo: u64 = p - 1;
while lo > floor && ascii_bits_has(l_lo, l_hi, data[(lo - 1) as usize]) {
lo = lo - 1;
}
let mut hi: u64 = p + 2;
while hi < n && ascii_bits_has(r_lo, r_hi, data[hi as usize]) {
hi = hi + 1;
}
spans.push(heme_regex::Span { lo, hi });
floor = hi;
scan = hi;
}
spans
}

#[inline(always)]
pub(crate) fn match_litchain_at(data: &[u8], start: u64, lead_len: u64, seg_cnt: u64, c_lo: [u64; 4], c_hi: [u64; 4], seg_cap: [u64; 4], seps: &Vec<Str>, g_lo: &mut [u64; 5], g_hi: &mut [u64; 5]) -> u64 {
let n: u64 = data.len() as u64;
let mut p: u64 = start.wrapping_add(lead_len);
let mut s: u64 = 0;
while s < seg_cnt {
let lo_m: u64 = c_lo[s as usize];
let hi_m: u64 = c_hi[s as usize];
if p >= n || !ascii_bits_has(lo_m, hi_m, data[p as usize]) {
return NO_END;
}
let cap_s: u64 = p;
p = p.wrapping_add(1);
while p < n && ascii_bits_has(lo_m, hi_m, data[p as usize]) {
p = p.wrapping_add(1);
}
let ci: u64 = seg_cap[s as usize];
if ci > 0 && ci <= 4 {
g_lo[ci as usize] = cap_s;
g_hi[ci as usize] = p;
}
let sep = &seps[s as usize];
let slen: u64 = sep.len() as u64;
if slen == 1 {
if p >= n || data[p as usize] != sep.as_bytes()[0] {
return NO_END;
}
p = p.wrapping_add(1);
} else if slen > 1 {
if slen > n.wrapping_sub(p) || data[p as usize] != sep.as_bytes()[0] || !rt::bytes::eq(&data[p as usize..p.wrapping_add(slen) as usize], sep.as_bytes()) {
return NO_END;
}
p = p.wrapping_add(slen);
}
s = s.wrapping_add(1);
}
g_lo[0] = start;
g_hi[0] = p;
p
}

pub(crate) fn fast_litchain_spare_max(parts: &Vec<CapPart>, n: u64, min_len: u64, seg_cnt: u64) -> Option<u64> {
if n == 0 || min_len == 0 {
return Some(0);
}
let mut g_cnt: u64 = 0;
let mut g_mask: u64 = 0;
let mut lit_bytes: u64 = 0;
let mut dup: bool = false;
for part in parts.iter() {
match part {
CapPart::Literal(text) => {
if text.len() as u64 > heme_regex::FAST_SPARE_LIMIT.wrapping_sub(lit_bytes) {
return None;
}
lit_bytes = lit_bytes.wrapping_add(text.len() as u64);
},
CapPart::Group(idx) => {
let bit: u64 = 1u64 << (*idx & 7);
if *idx == 0 || (g_mask & bit) != 0 {
dup = true;
}
g_mask = g_mask | bit;
g_cnt = g_cnt.wrapping_add(1);
},
}
}
let fixed_len: u64 = if min_len >= seg_cnt {
min_len.wrapping_sub(seg_cnt)
} else {
0
};
if !dup && lit_bytes <= fixed_len {
return if n <= heme_regex::FAST_SPARE_LIMIT {
Some(n)
} else {
None
};
}
let cap_lim = heme_regex::fast_lit_spare_cap_lim(n);
let eff: u64 = if g_cnt > 1 {
g_cnt
} else {
1
};
if eff > cap_lim / n {
return None;
}
let base: u64 = eff.wrapping_mul(n);
let max_m: u64 = n / min_len;
let extra: u64 = if !dup {
lit_bytes.wrapping_sub(fixed_len)
} else {
lit_bytes
};
if max_m == 0 || extra == 0 {
return if base <= cap_lim {
Some(base)
} else {
None
};
}
if base > cap_lim || extra > cap_lim.wrapping_sub(base) / max_m {
None
} else {
Some(base.wrapping_add(max_m.wrapping_mul(extra)))
}
}

#[inline(always)]
pub(crate) fn emit_litchain_spare(w: &mut SpareWriter, parts: &Vec<CapPart>, data: &[u8], g_lo: [u64; 5], g_hi: [u64; 5]) {
for part in parts.iter() {
match part {
CapPart::Literal(text) => if !text.is_empty() {
w.push_bytes(text.as_bytes());
},
CapPart::Group(idx) => if *idx <= 4 && g_hi[*idx as usize] > g_lo[*idx as usize] {
w.push_bytes(&data[g_lo[*idx as usize] as usize..g_hi[*idx as usize] as usize]);
},
}
}
}

pub(crate) fn push_litchain_groups(out: &mut Bytes, parts: &Vec<CapPart>, data: &[u8], g_lo: [u64; 5], g_hi: [u64; 5]) {
for part in parts.iter() {
match part {
CapPart::Literal(text) => rt::push_bytes(out, text.as_bytes()),
CapPart::Group(idx) => if *idx <= 4 {
rt::push_bytes(out, &data[g_lo[*idx as usize] as usize..g_hi[*idx as usize] as usize]);
},
}
}
}

pub(crate) fn replace_litchain_into(data: &[u8], lead: &str, k1: u64, k2: u64, c1: u8, c2: u8, seg_cnt: u64, c_lo: [u64; 4], c_hi: [u64; 4], seg_cap: [u64; 4], seps: &Vec<Str>, parts: &Vec<CapPart>, min_len: u64, max_repl: u64, out: &mut Bytes) -> u64 {
let n: u64 = data.len() as u64;
if n < min_len || lead.is_empty() {
return 0;
}
let starts: u64 = n - min_len + 1;
let lp = heme_regex::fast_lit_pair_from(lead.as_bytes(), k1, k2, c1, c2);
let mut g_lo: [u64; 5] = [0u64; 5];
let mut g_hi: [u64; 5] = [0u64; 5];
let mut first: u64 = starts;
let mut first_end: u64 = 0;
let mut scan: u64 = 0;
while scan < starts {
let h = heme_regex::fast_lit_find_from(data, scan, starts, lead.as_bytes(), lp);
if h >= starts {
return 0;
}
let e: u64 = match_litchain_at(data, h, lead.len() as u64, seg_cnt, c_lo, c_hi, seg_cap, seps, &mut g_lo, &mut g_hi);
if e != NO_END {
first = h;
first_end = e;
break;
}
scan = h + 1;
}
if first >= starts {
return 0;
}
let mut cnt: u64 = 1;
let mut emit_pos: u64 = first_end;
let mut at: u64 = first_end;
out.clear();
if max_repl == 0 && let Some(max_add) = fast_litchain_spare_max(parts, n, min_len, seg_cnt) {
let _ = write_spare(out, max_add, |w: &mut SpareWriter| {
if first > 0 {
w.push_bytes(&data[..first as usize]);
}
emit_litchain_spare(w, parts, data, g_lo, g_hi);
while at < starts {
let h = heme_regex::fast_lit_find_from(data, at, starts, lead.as_bytes(), lp);
if h >= starts {
break;
}
let e: u64 = match_litchain_at(data, h, lead.len() as u64, seg_cnt, c_lo, c_hi, seg_cap, seps, &mut g_lo, &mut g_hi);
if e == NO_END {
at = h + 1;
continue;
}
if h > emit_pos {
w.push_bytes(&data[emit_pos as usize..h as usize]);
}
emit_litchain_spare(w, parts, data, g_lo, g_hi);
emit_pos = e;
cnt = cnt + 1;
at = e;
}
if n > emit_pos {
w.push_bytes(&data[emit_pos as usize..n as usize]);
}
});
return cnt;
}
bytes_reserve(out, n);
rt::push_bytes(out, &data[..first as usize]);
push_litchain_groups(out, parts, data, g_lo, g_hi);
while at < starts && (max_repl == 0 || cnt < max_repl) {
let h = heme_regex::fast_lit_find_from(data, at, starts, lead.as_bytes(), lp);
if h >= starts {
break;
}
let e: u64 = match_litchain_at(data, h, lead.len() as u64, seg_cnt, c_lo, c_hi, seg_cap, seps, &mut g_lo, &mut g_hi);
if e == NO_END {
at = h + 1;
continue;
}
rt::push_bytes(out, &data[emit_pos as usize..h as usize]);
push_litchain_groups(out, parts, data, g_lo, g_hi);
emit_pos = e;
cnt = cnt + 1;
at = e;
}
rt::push_bytes(out, &data[emit_pos as usize..n as usize]);
cnt
}

pub(crate) fn collect_litchain_spans(data: &[u8], lead: &str, k1: u64, k2: u64, c1: u8, c2: u8, seg_cnt: u64, c_lo: [u64; 4], c_hi: [u64; 4], seg_cap: [u64; 4], seps: &Vec<Str>, max_repl: u64) -> Vec<heme_regex::Span> {
let mut spans: Vec<heme_regex::Span> = Vec::new();
if lead.is_empty() || data.len() <= lead.len() {
return spans;
}
let starts: u64 = data.len() as u64 - lead.len() as u64;
let lp = heme_regex::fast_lit_pair_from(lead.as_bytes(), k1, k2, c1, c2);
let mut g_lo: [u64; 5] = [0u64; 5];
let mut g_hi: [u64; 5] = [0u64; 5];
let mut at: u64 = 0;
while at < starts && (max_repl == 0 || (spans.len() as u64) < max_repl) {
let h = heme_regex::fast_lit_find_from(data, at, starts, lead.as_bytes(), lp);
if h >= starts {
break;
}
let e: u64 = match_litchain_at(data, h, lead.len() as u64, seg_cnt, c_lo, c_hi, seg_cap, seps, &mut g_lo, &mut g_hi);
if e == NO_END {
at = h + 1;
continue;
}
spans.push(heme_regex::Span { lo: h, hi: e });
at = e;
}
spans
}

pub(crate) fn push_litchain_parts(out: &mut Bytes, orig: &[u8], lo: u64, hi: u64, lead_len: u64, seg_cnt: u64, c_lo: [u64; 4], c_hi: [u64; 4], seg_cap: [u64; 4], seps: &Vec<Str>, parts: &Vec<CapPart>) {
let mut g_lo: [u64; 5] = [0u64; 5];
let mut g_hi: [u64; 5] = [0u64; 5];
let _ = match_litchain_at(&orig[..hi as usize], lo, lead_len, seg_cnt, c_lo, c_hi, seg_cap, seps, &mut g_lo, &mut g_hi);
push_litchain_groups(out, parts, orig, g_lo, g_hi);
}
