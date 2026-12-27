//! `apps/bsed/fast/scan/translit_filter.blood`.
use crate::*;

// ---------------------------------------------------------------------------
// Path B: whole-buffer translit
// ---------------------------------------------------------------------------
/// Contiguous-range shift translit in place: 64 bytes per iteration via 2x `u8x32`.
pub(crate) fn fast_translit_shift_inplace(buf: &mut [u8], lo: u8, hi: u8, delta: u8) {
if lo > hi || delta == 0 {
return;
}
let n: u64 = buf.len() as u64;
let lo_v: U8x32 = U8x32::splat(lo);
let span: u8 = hi.wrapping_sub(lo);
let dv: U8x32 = U8x32::splat(delta);
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let w0_: &[_; 64] = rt::window(buf, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
let m0: M8x32 = (v0 - lo_v).le(U8x32::splat(span));
let m1: M8x32 = (v1 - lo_v).le(U8x32::splat(span));
let r0: U8x32 = m0.select(v0 + dv, v0);
let r1: U8x32 = m1.select(v1 + dv, v1);
r0.store(buf, at as usize);
r1.store(buf, at.wrapping_add(32) as usize);
at = at.wrapping_add(64);
}
while at < n {
let b: u8 = buf[at as usize];
if b >= lo && b <= hi {
buf[at as usize] = b.wrapping_add(delta);
}
at = at.wrapping_add(1);
}
}

/// Stage `src` through an L1 stack block (4096 bytes when `len >= FAST_BLOCK_MIN`, else 64 bytes),
/// transforming each chunk directly into the scratch block before appending to `dst`.
pub(crate) fn fast_translit_staged_into(src: &[u8], dst: &mut Bytes, mut apply: impl FnMut(&[u8], &mut [u8])) {
let n: u64 = src.len() as u64;
if n >= FAST_BLOCK_MIN {
bytes_reserve(dst, n);
let mut block: [u8; 4096] = [0u8; 4096];
let mut at: u64 = 0;
while at < n {
let take: u64 = if n.wrapping_sub(at) >= 4096 {
4096
} else {
n.wrapping_sub(at)
};
apply(&src[at as usize..at.wrapping_add(take) as usize], &mut block);
rt::push_bytes(dst, &block[..take as usize]);
at = at.wrapping_add(take);
}
return;
}
let mut block: [u8; 64] = [0u8; 64];
let mut at: u64 = 0;
while at < n {
let take: u64 = if n.wrapping_sub(at) >= 64 {
64
} else {
n.wrapping_sub(at)
};
apply(&src[at as usize..at.wrapping_add(take) as usize], &mut block);
rt::push_bytes(dst, &block[..take as usize]);
at = at.wrapping_add(take);
}
}

#[inline(always)]
pub(crate) fn fast_translit_shift_chunk(w: &[u8], lo: u8, hi: u8, delta: u8, out: &mut [u8]) {
let n: u64 = w.len() as u64;
if (out.len() as u64) < n {
return;
}
let lo_v: U8x32 = U8x32::splat(lo);
let span: u8 = hi.wrapping_sub(lo);
let dv: U8x32 = U8x32::splat(delta);
let mut j: u64 = 0;
while n.wrapping_sub(j) >= 64 {
let w1_: &[_; 64] = rt::window(w, j);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let m0: M8x32 = (v0 - lo_v).le(U8x32::splat(span));
let m1: M8x32 = (v1 - lo_v).le(U8x32::splat(span));
m0.select(v0 + dv, v0).store(out, j as usize);
m1.select(v1 + dv, v1).store(out, j.wrapping_add(32) as usize);
j = j.wrapping_add(64);
}
while j < n {
let b: u8 = w[j as usize];
out[j as usize] = if b >= lo && b <= hi {
b.wrapping_add(delta)
} else {
b
};
j = j.wrapping_add(1);
}
}

pub(crate) fn fast_translit_shift_into(src: &[u8], lo: u8, hi: u8, delta: u8, dst: &mut Bytes) {
if lo > hi || delta == 0 {
rt::push_bytes(dst, src);
return;
}
fast_translit_staged_into(src, dst, |w, out| fast_translit_shift_chunk(w, lo, hi, delta, out));
}

/// LUT apply in place: SIMD for `<= 6` disjoint shift runs (`n >= 512`), else 8-byte `u64` scalar LUT.
pub(crate) fn fast_translit_lut_inplace(buf: &mut [u8], lut: [u8; 256]) {
let n: u64 = buf.len() as u64;
if n >= 512 {
let mut los: [u8; 6] = [0u8; 6];
let mut sps: [u8; 6] = [0u8; 6];
let mut ds: [u8; 6] = [0u8; 6];
let mut nr: u64 = 0;
let mut k: u64 = 0;
while k < 256 {
let d: u8 = lut[k as usize].wrapping_sub(k as u8);
if d == 0 {
k = k.wrapping_add(1);
continue;
}
if nr >= 6 {
nr = 7;
break;
}
let mut j: u64 = k.wrapping_add(1);
while j < 256 && lut[j as usize].wrapping_sub(j as u8) == d {
j = j.wrapping_add(1);
}
los[nr as usize] = k as u8;
sps[nr as usize] = j.wrapping_sub(1).wrapping_sub(k) as u8;
ds[nr as usize] = d;
nr = nr.wrapping_add(1);
k = j;
}
if nr <= 6 {
let mut at: u64 = 0;
while nr > 0 && n.wrapping_sub(at) >= 64 {
let w2_: &[_; 64] = rt::window(buf, at);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
let mut o0: U8x32 = v0;
let mut o1: U8x32 = v1;
for r in 0u64..nr {
let lv: U8x32 = U8x32::splat(los[r as usize]);
let dv: U8x32 = U8x32::splat(ds[r as usize]);
let sp: u8 = sps[r as usize];
o0 = (v0 - lv).le(U8x32::splat(sp)).select(v0 + dv, o0);
o1 = (v1 - lv).le(U8x32::splat(sp)).select(v1 + dv, o1);
}
o0.store(buf, at as usize);
o1.store(buf, at.wrapping_add(32) as usize);
at = at.wrapping_add(64);
}
if nr > 0 {
while at < n {
buf[at as usize] = lut[buf[at as usize] as u64 as usize];
at = at.wrapping_add(1);
}
}
return;
}
}
let mut i: u64 = 0;
if n >= 8 {
let lim: u64 = n.wrapping_sub(8);
while i <= lim {
let w: u64 = load_u64_le(buf, i);
let o: u64 = lut[(w & 255) as usize] as u64 | ((lut[((w >> 8u64) & 255) as usize] as u64) << 8u64) | ((lut[((w >> 16u64) & 255) as usize] as u64) << 16u64) | ((lut[((w >> 24u64) & 255) as usize] as u64) << 24u64) | ((lut[((w >> 32u64) & 255) as usize] as u64) << 32u64) | ((lut[((w >> 40u64) & 255) as usize] as u64) << 40u64) | ((lut[((w >> 48u64) & 255) as usize] as u64) << 48u64) | ((lut[((w >> 56u64) & 255) as usize] as u64) << 56u64);
store_u64_le(buf, i, o);
i = i.wrapping_add(8);
}
}
while i < n {
buf[i as usize] = lut[buf[i as usize] as u64 as usize];
i = i.wrapping_add(1);
}
}

pub(crate) fn fast_chunk_translit(prog: &Program, lut_id: LutId, shift: Option<FastShift>, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
fast_begin_all(stage, st, data);
let lid: u64 = lut_id.raw as u64;
if lid >= prog.luts.len() as u64 {
fast_end_all(st, data);
if stage.is_empty() {
return true;
}
rt::push_bytes(stage, data);
return false;
}
match shift {
Some(sh) => fast_translit_shift_into(data, sh.lo, sh.hi, sh.delta, stage),
None => {
let lut: [u8; 256] = fast_effective_lut(prog.luts[lid as usize], st.sep);
fast_translit_lut_into(data, lut, stage);
},
}
fast_end_all(st, data);
false
}

/// Scalar LUT apply batched via a stack block (avoids per-byte `Bytes.push_byte` calls).
pub(crate) fn fast_translit_lut_into(src: &[u8], lut: [u8; 256], dst: &mut Bytes) {
fast_translit_staged_into(src, dst, |w, out| {
let n: u64 = w.len() as u64;
if (out.len() as u64) < n {
return;
}
let mut j: u64 = 0;
while n.wrapping_sub(j) >= 8 {
out[j as usize] = lut[w[j as usize] as u64 as usize];
out[j.wrapping_add(1) as usize] = lut[w[j.wrapping_add(1) as usize] as u64 as usize];
out[j.wrapping_add(2) as usize] = lut[w[j.wrapping_add(2) as usize] as u64 as usize];
out[j.wrapping_add(3) as usize] = lut[w[j.wrapping_add(3) as usize] as u64 as usize];
out[j.wrapping_add(4) as usize] = lut[w[j.wrapping_add(4) as usize] as u64 as usize];
out[j.wrapping_add(5) as usize] = lut[w[j.wrapping_add(5) as usize] as u64 as usize];
out[j.wrapping_add(6) as usize] = lut[w[j.wrapping_add(6) as usize] as u64 as usize];
out[j.wrapping_add(7) as usize] = lut[w[j.wrapping_add(7) as usize] as u64 as usize];
j = j.wrapping_add(8);
}
while j < n {
out[j as usize] = lut[w[j as usize] as u64 as usize];
j = j.wrapping_add(1);
}
});
}

pub(crate) fn fast_translit_into(src: &[u8], lut: [u8; 256], dst: &mut Bytes) {
fast_translit_lut_into(src, lut, dst);
}

// ---------------------------------------------------------------------------
// Path C: line filter (/re/d, -n /re/p)
// ---------------------------------------------------------------------------
pub(crate) fn fast_chunk_line_filter(prog: &Program, re: RegexId, action: FilterAction, data: &[u8], st: &mut FastRun, stage: &mut Bytes, scratch: &mut RegexScratch) -> Result<bool, SedError> {
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return Ok(false);
}
if !st.pend && stage.is_empty() {
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, icase } => {
let nv = needle;
if !nv.is_empty() && rt::bytes::find_byte(nv, 0, nv.len() as u64, st.sep) == nv.len() as u64 {
return Ok(if *icase {
fast_filter_lit_ci(nv, matches!(action, FilterAction::DeleteMatch), data, st, stage)
} else {
fast_filter_lit_cs(nv, matches!(action, FilterAction::DeleteMatch), data, st, stage)
});
}
},
_ => {
if prog.regexes[rid as usize].exact_prefix_lit && !prog.regexes[rid as usize].icase && !prog.regexes[rid as usize].multiline {
let pv = &prog.regexes[rid as usize].prefilter_lit;
if !pv.is_empty() && rt::bytes::find_byte(pv, 0, pv.len() as u64, st.sep) == pv.len() as u64 {
return Ok(fast_filter_prefix(pv, matches!(action, FilterAction::DeleteMatch), data, st, stage));
}
}
},
}
}
fast_filter_regex(prog, rid, action, data, st, stage, scratch)
}

#[inline(always)]
pub(crate) fn fast_filter_record(data: &[u8], ls: u64, le: u64, is_del: bool, emit_from: &mut u64, pend_s: &mut u64, pend_e: &mut u64, had: &mut bool, stage: &mut Bytes) {
if is_del {
if ls > *emit_from {
rt::push_bytes(stage, &data[*emit_from as usize..ls as usize]);
}
*emit_from = le;
} else if !*had {
*pend_s = ls;
*pend_e = le;
} else if ls == *pend_e {
*pend_e = le;
} else {
rt::push_bytes(stage, &data[*pend_s as usize..*pend_e as usize]);
*pend_s = ls;
*pend_e = le;
}
*had = true;
}

#[inline(always)]
pub(crate) fn fast_find_lit_or_icase(data: &[u8], from: u64, needle: &[u8], icase: bool, lp: heme_regex::FastLitPair, ip: heme_regex::FastIcasePair) -> u64 {
if icase {
fast_icase_find_from(data, from, needle, ip)
} else if lp.m == 1 {
rt::bytes::find_byte(data, from, data.len() as u64, lp.c1)
} else {
fast_lit_find_from(data, from, needle, lp)
}
}

/// Path G: identity passthrough (`''`, `-n p`) or line duplication (`p`).
pub(crate) fn fast_chunk_identity(dup: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes, slab: &mut Bytes) -> FastChunkOut {
fast_begin_all(stage, st, data);
fast_end_all(st, data);
let n: u64 = data.len() as u64;
let sep: u8 = st.sep;
if !dup {
if stage.is_empty() {
return FastChunkOut::Passthrough;
}
rt::push_bytes(stage, data);
return FastChunkOut::Stage;
}
if stage.is_empty() && n <= heme_regex::FAST_SPARE_LIMIT.wrapping_sub(1) / 2 {
let slen: u64 = fast_slab_ensure(slab, n.wrapping_mul(2).wrapping_add(1).wrapping_add(FAST_SLAB_PAD));
let dst = &mut slab[..slen as usize];
let mut pos: u64 = 0;
let mut op: u64 = 0;
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let mut mask: u64 = rt::bytes::mask64(data, at, sep);
while mask != 0 {
let le: u64 = at.wrapping_add(mask.trailing_zeros() as u64).wrapping_add(1);
mask = rt::u64_::clear_lowest(mask);
let ln: u64 = le.wrapping_sub(pos);
op = fast_copy_wild(dst, op, data, pos, ln);
op = fast_copy_wild(dst, op, data, pos, ln);
pos = le;
}
at = at.wrapping_add(64);
}
while pos < n {
let nl: u64 = rt::bytes::find_byte(data, if pos > at {
pos
} else {
at
}, n, sep);
if nl < n {
let ln: u64 = nl.wrapping_add(1).wrapping_sub(pos);
op = fast_copy_wild(dst, op, data, pos, ln);
op = fast_copy_wild(dst, op, data, pos, ln);
pos = nl.wrapping_add(1);
} else {
let ln: u64 = n.wrapping_sub(pos);
op = fast_copy_wild(dst, op, data, pos, ln);
dst[op as usize] = sep;
op = fast_copy_wild(dst, op.wrapping_add(1), data, pos, ln);
break;
}
}
return FastChunkOut::Slab(op);
}
let mut pos: u64 = 0;
while pos < n {
let nl: u64 = rt::bytes::find_byte(data, pos, n, sep);
if nl < n {
rt::push_bytes(stage, &data[pos as usize..nl.wrapping_add(1) as usize]);
rt::push_bytes(stage, &data[pos as usize..nl.wrapping_add(1) as usize]);
pos = nl.wrapping_add(1);
} else {
rt::push_bytes(stage, &data[pos as usize..n as usize]);
rt::push_byte(stage, sep);
rt::push_bytes(stage, &data[pos as usize..n as usize]);
break;
}
}
FastChunkOut::Stage
}

/// Path H: literal regex range filter (`/START/,/END/d`, `-n /START/,/END/p`, plus `!`).
pub(crate) fn fast_chunk_line_range(prog: &Program, re1: RegexId, re2: RegexId, action: FilterAction, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
let RegexEngine::Literal { needle: nd1, icase: ic1 } = &prog.regexes[re1.raw as u64 as usize].engine else {
return false;
};
let RegexEngine::Literal { needle: nd2, icase: ic2 } = &prog.regexes[re2.raw as u64 as usize].engine else {
return false;
};
let n1 = nd1;
let n2 = nd2;
let lp1 = if *ic1 {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
} else {
heme_regex::fast_lit_pair_new(n1)
};
let ip1 = if *ic1 {
heme_regex::fast_icase_pair_new(n1)
} else {
heme_regex::FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 }
};
let lp2 = if *ic2 {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
} else {
heme_regex::fast_lit_pair_new(n2)
};
let ip2 = if *ic2 {
heme_regex::fast_icase_pair_new(n2)
} else {
heme_regex::FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 }
};
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let is_del: bool = matches!(action, FilterAction::DeleteMatch);
let mut active: bool = st.range_active;
let mut pos: u64 = 0;
let mut emit: u64 = 0;
let mut had: bool = false;
while pos < n {
let hit: u64 = if !active {
fast_find_lit_or_icase(data, pos, n1, *ic1, lp1, ip1)
} else {
fast_find_lit_or_icase(data, pos, n2, *ic2, lp2, ip2)
};
if hit >= n {
break;
}
let le: u64 = fast_line_end(data, hit.wrapping_add((if !active {
n1.len() as u64
} else {
n2.len() as u64
})), sep);
let cut: u64 = if !active {
fast_line_begin_simd(data, hit, sep)
} else {
le
};
if is_del != active {
fast_emit_span(stage, st, &data[emit as usize..cut as usize]);
} else {
emit = cut;
}
active = !active;
had = true;
pos = le;
}
st.range_active = active;
if is_del != active {
if !had && !st.pend && stage.is_empty() {
st.pend = data[n.wrapping_sub(1) as usize] != sep;
return true;
}
fast_emit_span(stage, st, &data[emit as usize..n as usize]);
}
false
}

#[inline(always)]
pub(crate) fn fast_filter_literal_impl(needle: &[u8], icase: bool, is_del: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
let lp = if icase {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
} else {
heme_regex::fast_lit_pair_new(needle)
};
let ip = if icase {
heme_regex::fast_icase_pair_new(needle)
} else {
heme_regex::FastIcasePair { k1: 0, k2: 0, q0: 0, q1: 0, fm0: 0, fm1: 0, m: 0, k3: 0, tail: 0, c1: 0, m1: 0, c2: 0, m2: 0, c3: 0, m3: 0 }
};
let mut hit: u64 = fast_find_lit_or_icase(data, 0, needle, icase, lp, ip);
if hit >= n {
if is_del {
st.pend = data[n.wrapping_sub(1) as usize] != sep;
return true;
}
return false;
}
if is_del {
bytes_reserve(stage, n);
}
let mut emit_from: u64 = 0;
let mut pend_s: u64 = 0;
let mut pend_e: u64 = 0;
let mut had: bool = false;
let mut pos: u64 = 0;
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
while hit < n {
let ls: u64 = fast_line_begin_simd(data, hit, sep);
let le: u64 = fast_line_end(data, hit.wrapping_add(m), sep);
fast_filter_record(data, ls, le, is_del, &mut emit_from, &mut pend_s, &mut pend_e, &mut had, stage);
pos = le;
if pos >= starts {
break;
}
hit = fast_find_lit_or_icase(data, pos, needle, icase, lp, ip);
}
if is_del {
if emit_from < n {
rt::push_bytes(stage, &data[emit_from as usize..n as usize]);
}
} else if had {
rt::push_bytes(stage, &data[pend_s as usize..pend_e as usize]);
}
let sl: u64 = stage.len() as u64;
if sl > 0 {
st.pend = stage[sl.wrapping_sub(1) as usize] != sep;
}
false
}

pub(crate) fn fast_filter_lit_cs(needle: &[u8], is_del: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
fast_filter_literal_impl(needle, false, is_del, data, st, stage)
}

pub(crate) fn fast_filter_lit_ci(needle: &[u8], is_del: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
fast_filter_literal_impl(needle, true, is_del, data, st, stage)
}

/// Start-anchored literal filter (`/^lit/d`, `-n '/^lit/p'`) using `((sep_m << 1) | prev) & lit_m`.
pub(crate) fn fast_filter_prefix(needle: &[u8], is_del: bool, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let m: u64 = needle.len() as u64;
let c0: u8 = needle[0];
let all: u64 = 0xFFFF_FFFF_FFFF_FFFF;
let mut emit_from: u64 = 0;
let mut pend_s: u64 = 0;
let mut pend_e: u64 = 0;
let mut had: bool = false;
let mut prev_sep: u64 = 1;
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let sep_m: u64 = rt::bytes::mask64(data, at, sep);
let mut starts_m: u64 = ((sep_m << 1u64) | prev_sep) & rt::bytes::mask64(data, at, c0);
prev_sep = sep_m >> 63u64;
let mut jumped: bool = false;
while starts_m != 0 {
let tz: u64 = starts_m.trailing_zeros() as u64;
starts_m = rt::u64_::clear_lowest(starts_m);
let ls: u64 = at.wrapping_add(tz);
if m > 1 && (n.wrapping_sub(ls) < m || !rt::bytes::eq(&data[ls as usize..ls.wrapping_add(m) as usize], needle)) {
continue;
}
if !had && is_del {
bytes_reserve(stage, n);
}
let after: u64 = sep_m & all.wrapping_shl(tz as u32);
let le: u64 = if after != 0 {
at.wrapping_add(after.trailing_zeros() as u64).wrapping_add(1)
} else {
fast_line_end(data, ls.wrapping_add(m), sep)
};
fast_filter_record(data, ls, le, is_del, &mut emit_from, &mut pend_s, &mut pend_e, &mut had, stage);
if after == 0 {
at = le;
prev_sep = 1;
jumped = true;
break;
}
}
if !jumped {
at = at.wrapping_add(64);
}
}
while at < n {
if prev_sep != 0 && data[at as usize] == c0 && (m == 1 || (n.wrapping_sub(at) >= m && rt::bytes::eq(&data[at as usize..at.wrapping_add(m) as usize], needle))) {
if !had && is_del {
bytes_reserve(stage, n);
}
let le: u64 = fast_line_end(data, at.wrapping_add(m), sep);
fast_filter_record(data, at, le, is_del, &mut emit_from, &mut pend_s, &mut pend_e, &mut had, stage);
at = le;
prev_sep = if le > 0 && data[le.wrapping_sub(1) as usize] == sep {
1
} else {
0
};
} else {
prev_sep = if data[at as usize] == sep {
1
} else {
0
};
at = at.wrapping_add(1);
}
}
if !had {
if is_del {
st.pend = data[n.wrapping_sub(1) as usize] != sep;
return true;
}
return false;
}
if is_del {
if emit_from < n {
rt::push_bytes(stage, &data[emit_from as usize..n as usize]);
}
} else {
rt::push_bytes(stage, &data[pend_s as usize..pend_e as usize]);
}
let sl: u64 = stage.len() as u64;
if sl > 0 {
st.pend = stage[sl.wrapping_sub(1) as usize] != sep;
}
false
}

/// Regex engine: a required literal jumps between candidate lines, then one `is_match` per line.
/// Caches the empty-line match result and skips consecutive empty lines with `mask64`.
pub(crate) fn fast_filter_regex(prog: &Program, rid: u64, action: FilterAction, data: &[u8], st: &mut FastRun, stage: &mut Bytes, scratch: &mut RegexScratch) -> Result<bool, SedError> {
fast_ensure_scratch(prog, st, scratch);
let sep: u8 = st.sep;
let n: u64 = data.len() as u64;
let jump: bool = fast_prefilter_usable(prog, rid, sep);
let jump_lp = if jump {
heme_regex::fast_lit_pair_new(&prog.regexes[rid as usize].prefilter_lit)
} else {
heme_regex::FastLitPair { k1: 0, k2: 0, q0: 0, q1: 0, m: 0, k3: 0, tail: 0, c1: 0, c2: 0, c3: 0 }
};
// 0 = unknown, 1 = false, 2 = true
let mut empty_state: u8 = 0;
let mut pos: u64 = 0;
let mut emit_from: u64 = 0;
while pos < n {
if !jump && data[pos as usize] == sep {
let matched_empty: bool = if empty_state == 0 {
let m: bool = fast_engine_matches(prog, rid, &data[pos as usize..pos as usize], scratch)?;
empty_state = if m {
2
} else {
1
};
m
} else {
empty_state == 2
};
let mut run_end: u64 = pos + 1;
while n - run_end >= 64 {
let nm: u64 = !rt::bytes::mask64(data, run_end, sep);
if nm != 0 {
run_end += nm.trailing_zeros() as u64;
break;
}
run_end += 64;
}
while run_end < n && data[run_end as usize] == sep {
run_end += 1;
}
if matched_empty {
match action {
FilterAction::DeleteMatch => {
fast_emit_span(stage, st, &data[emit_from as usize..pos as usize]);
emit_from = run_end;
},
FilterAction::PrintMatch => fast_emit_span(stage, st, &data[pos as usize..run_end as usize]),
}
}
pos = run_end;
continue;
}
let ls: u64 = if jump {
let hit: u64 = fast_lit_find_from(data, pos, &prog.regexes[rid as usize].prefilter_lit, jump_lp);
if hit >= n {
break;
}
fast_line_begin_simd(data, hit, sep)
} else {
pos
};
let nl: u64 = rt::bytes::find_byte(data, ls, n, sep);
let chomped: bool = nl < n;
let le: u64 = if chomped {
nl + 1
} else {
n
};
let matched: bool = fast_engine_matches(prog, rid, &data[ls as usize..nl as usize], scratch)?;
if matched {
match action {
FilterAction::DeleteMatch => {
fast_emit_span(stage, st, &data[emit_from as usize..ls as usize]);
emit_from = le;
},
FilterAction::PrintMatch => fast_emit_span(stage, st, &data[ls as usize..le as usize]),
}
}
pos = le;
}
match action {
FilterAction::DeleteMatch => {
if emit_from == 0 && !st.pend && stage.is_empty() {
st.pend = data[(n - 1) as usize] != sep;
return Ok(true);
}
fast_emit_span(stage, st, &data[emit_from as usize..n as usize]);
},
FilterAction::PrintMatch => {},
}
Ok(false)
}

// ---------------------------------------------------------------------------
// Path D: line-number slices (Np, N,Mp, Nd, N,Md, Nq)
// ---------------------------------------------------------------------------
pub(crate) fn fast_chunk_line_slice(op: LineSliceOp, start_line: u64, end_line: u64, quit_code: u8, data: &[u8], st: &mut FastRun, stage: &mut Bytes) -> bool {
let lines: u64 = fast_count_lines(data, st.sep);
let total_seps: u64 = if data[data.len() - 1] == st.sep {
lines
} else {
lines - 1
};
let lo: u64 = st.line_no + 1;
match op {
LineSliceOp::QuitAt => fast_slice_quit(start_line, quit_code, data, lines, total_seps, st, stage),
LineSliceOp::PrintRange => {
fast_slice_print(start_line, end_line, data, lines, total_seps, lo, st, stage);
false
},
LineSliceOp::DeleteRange => fast_slice_delete(start_line, end_line, data, lines, lo, st, stage),
}
}

/// `Nq`: copy through the end of line N (plus the separator `q` adds to an unchomped line), quit.
pub(crate) fn fast_slice_quit(start_line: u64, quit_code: u8, data: &[u8], lines: u64, total_seps: u64, st: &mut FastRun, stage: &mut Bytes) -> bool {
let sep: u8 = st.sep;
if start_line <= st.line_no {
st.quit = Some(quit_code);
st.stop = true;
return false;
}
let want: u64 = start_line - st.line_no;
if want > lines {
st.line_no += lines;
if !st.pend && stage.is_empty() {
st.pend = data[data.len() - 1] != sep;
return true;
}
if st.pend {
rt::push_byte(stage, sep);
}
rt::push_bytes(stage, data);
st.pend = data[data.len() - 1] != sep;
return false;
}
if st.pend {
rt::push_byte(stage, sep);
st.pend = false;
}
if want <= total_seps {
let (end, _) = fast_find_nth_sep_scan(data, want, sep);
rt::push_bytes(stage, &data[..end as usize]);
if data[(end - 1) as usize] != sep {
rt::push_byte(stage, sep);
}
} else {
rt::push_bytes(stage, data);
rt::push_byte(stage, sep);
}
st.pend = false;
st.quit = Some(quit_code);
st.stop = true;
false
}

/// `-n Np` / `-n N,Mp`: emit lines N..M and stop reading once line M is past.
pub(crate) fn fast_slice_print(start_line: u64, end_line: u64, data: &[u8], lines: u64, total_seps: u64, lo: u64, st: &mut FastRun, stage: &mut Bytes) {
let sep: u8 = st.sep;
if end_line < lo {
st.stop = true;
return;
}
let hi: u64 = lo + lines - 1;
if start_line > hi {
st.line_no += lines;
return;
}
let skip: u64 = if start_line > lo {
start_line - lo
} else {
0
};
if skip > total_seps {
st.line_no += lines;
return;
}
let (off1, f1) = fast_find_nth_sep_scan(data, skip, sep);
let first: u64 = lo + skip;
if end_line < first {
st.line_no += lines;
return;
}
let want2: u64 = end_line - first + 1;
let rem_seps: u64 = total_seps - f1;
if want2 <= rem_seps {
let (off2, _) = fast_find_nth_sep_scan(&data[off1 as usize..data.len()], want2, sep);
fast_emit_span(stage, st, &data[off1 as usize..(off1 + off2) as usize]);
st.stop = true;
} else {
fast_emit_span(stage, st, &data[off1 as usize..data.len()]);
}
st.line_no += lines;
}

/// `Nd` / `N,Md`: keep lines before N and after M, drop the rest.
pub(crate) fn fast_slice_delete(start_line: u64, end_line: u64, data: &[u8], lines: u64, lo: u64, st: &mut FastRun, stage: &mut Bytes) -> bool {
let sep: u8 = st.sep;
let hi: u64 = lo + lines - 1;
if hi < start_line || lo > end_line {
st.line_no += lines;
if !st.pend && stage.is_empty() {
st.pend = data[data.len() - 1] != sep;
return true;
}
fast_emit_span(stage, st, data);
return false;
}
let skip_pre: u64 = if start_line > lo {
start_line - lo
} else {
0
};
let (off1, _) = fast_find_nth_sep_scan(data, skip_pre, sep);
fast_emit_span(stage, st, &data[..off1 as usize]);
if end_line < hi {
let skip_del: u64 = end_line + 1 - lo - skip_pre;
let (rel2, _) = fast_find_nth_sep_scan(&data[off1 as usize..data.len()], skip_del, sep);
fast_emit_span(stage, st, &data[(off1 + rel2) as usize..data.len()]);
}
st.line_no += lines;
false
}
