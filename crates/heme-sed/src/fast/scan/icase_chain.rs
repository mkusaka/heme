//! `apps/bsed/fast/scan/icase_chain.blood`.
use crate::*;

/// ASCII case-insensitive literal search in `src[from..src.len]`, returning `src.len` if absent.
#[inline(always)]
pub(crate) fn fast_icase_find_from(src: &[u8], from: u64, needle: &[u8], ip: heme_regex::FastIcasePair) -> u64 {
let n: u64 = src.len() as u64;
let m = ip.m;
if m == 0 {
return from;
}
if from >= n || n.wrapping_sub(from) < m {
return n;
}
let starts: u64 = n.wrapping_sub(m).wrapping_add(1);
let hit = heme_regex::fast_icase_find_from(src, from, starts, needle, ip);
if hit < starts {
hit
} else {
n
}
}

/// In-place equal-length substitution for `s/lit/repl/`, `s/lit/repl/I`, and `s/lit/repl/gI`.
pub(crate) fn fast_lit_replace_one_inplace(buf: &mut Bytes, cut: u64, needle: &[u8], repl: &[u8], icase: bool, global: bool, sep: u8) {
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
let mut cur: u64 = if icase {
fast_icase_find_from(&buf[..cut as usize], 0, needle, ip)
} else {
fast_lit_find_from(&buf[..cut as usize], 0, needle, lp)
};
if cur >= cut {
return;
}
let s = &mut buf[..cut as usize];
let r0: u8 = repl[0];
while cur < cut {
if m == 1 {
s[cur as usize] = r0;
} else {
let _ = copy_into(&mut s[cur as usize..cur.wrapping_add(m) as usize], repl);
}
let next: u64 = if global {
cur.wrapping_add(m)
} else {
fast_line_end(s, cur.wrapping_add(m), sep)
};
if next >= cut {
break;
}
cur = if icase {
fast_icase_find_from(s, next, needle, ip)
} else {
fast_lit_find_from(s, next, needle, lp)
};
}
}

/// Whole-chunk single literal substitution (`s/lit/repl/`, `s/lit/repl/I`, `s/lit/repl/gI`) into `stage` (`memcpy`).
pub(crate) fn fast_single_lit_chunk(data: &[u8], needle: &[u8], repl: &[u8], icase: bool, global: bool, sep: u8, stage: &mut Bytes) -> FastChunkOut {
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
let mut cur: u64 = if icase {
fast_icase_find_from(data, 0, needle, ip)
} else {
fast_lit_find_from(data, 0, needle, lp)
};
if cur >= n {
if stage.is_empty() {
return FastChunkOut::Passthrough;
}
rt::push_bytes(stage, data);
return FastChunkOut::Stage;
}
bytes_reserve(stage, n);
let mut emit: u64 = 0;
while cur < n {
rt::push_bytes(stage, &data[emit as usize..cur as usize]);
rt::push_bytes(stage, repl);
emit = cur.wrapping_add(m);
let next: u64 = if global {
emit
} else {
fast_line_end(data, emit, sep)
};
if next >= n {
break;
}
cur = if icase {
fast_icase_find_from(data, next, needle, ip)
} else {
fast_lit_find_from(data, next, needle, lp)
};
}
rt::push_bytes(stage, &data[emit as usize..n as usize]);
FastChunkOut::Stage
}

// ---------------------------------------------------------------------------
// Path A: chained global literal substitutions (whole-buffer SIMD)
// ---------------------------------------------------------------------------
/// Runs one `GlobalLiteralChain` stage into `dst` only if it matches; returns `true` when matched.
/// When `needle` and `repl` are both 1 byte, returns `false` if `pat == rep` or `pat` is absent.
pub(crate) fn fast_literal_stage_if_match(src: &[u8], prog: &Program, subst_id: SubstId, dst: &mut Bytes) -> bool {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 {
return false;
}
let Some(re) = prog.substs[sid as usize].re else {
return false;
};
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return false;
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => {
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
if nv.len() == 1 && rv.len() == 1 {
let pat: u8 = nv[0];
let rep: u8 = rv[0];
if pat == rep || rt::bytes::find_byte(src, 0, src.len() as u64, pat) >= src.len() as u64 {
return false;
}
fast_replace_byte(src, pat, rep, dst);
true
} else {
fast_literal_into_if_match(src, nv, rv, dst)
}
},
_ => false,
}
}

/// Applies an equal-length literal stage in place on `buf` when eligible, returning `true` if handled.
pub(crate) fn fast_literal_stage_try_inplace(buf: &mut Bytes, prog: &Program, subst_id: SubstId) -> bool {
let sid: u64 = subst_id.raw as u64;
if sid >= prog.substs.len() as u64 {
return false;
}
let Some(re) = prog.substs[sid as usize].re else {
return false;
};
let rid: u64 = re.raw as u64;
if rid >= prog.regexes.len() as u64 {
return false;
}
match &prog.regexes[rid as usize].engine {
RegexEngine::Literal { needle, .. } => {
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
if nv.is_empty() || nv.len() != rv.len() {
return false;
}
let n: u64 = buf.len() as u64;
if nv.len() == 1 {
let pat: u8 = nv[0];
let rep: u8 = rv[0];
if pat != rep {
let s = &mut buf[..n as usize];
fast_replace_byte_inplace(s, pat, rep);
}
} else if !rt::bytes::eq(nv, rv) {
let hit: u64 = rt::bytes::find(buf, 0, n, nv);
if hit < n {
let lp = heme_regex::fast_lit_pair_new(nv);
let s = &mut buf[..n as usize];
fast_lit_replace_inplace(s, hit, nv, rv, lp);
}
}
true
},
_ => false,
}
}

/// Path A: applies every literal stage in order, skipping unchanged stages and writing the last
/// stage directly into `stage`. Returns `true` when `data` itself can be emitted unchanged.
pub(crate) fn fast_chunk_literal_chain(prog: &Program, data: &[u8], st: &mut FastRun, stage: &mut Bytes, buf_a: &mut Bytes, buf_b: &mut Bytes, slab: &mut Bytes) -> FastChunkOut {
fast_begin_all(stage, st, data);
let n: u64 = prog.instrs.len() as u64;
if n == 1 {
if stage.is_empty() {
if let Op::Subst(subst_id) = prog.instrs[0].op {
let sid: u64 = subst_id.raw as u64;
if sid < prog.substs.len() as u64 && let Some(re) = prog.substs[sid as usize].re && (re.raw as u64) < prog.regexes.len() as u64 {
if let RegexEngine::Literal { needle, .. } = &prog.regexes[re.raw as u64 as usize].engine {
let nv = needle;
let rv = &prog.substs[sid as usize].plain_repl;
if !nv.is_empty() && !(nv.len() == 1 && rv.len() == 1) {
let hit: u64 = if nv.len() == 1 {
rt::bytes::find_byte(data, 0, data.len() as u64, nv[0])
} else {
rt::bytes::find(data, 0, data.len() as u64, nv)
};
if hit >= data.len() as u64 {
fast_end_all(st, data);
return FastChunkOut::Passthrough;
}
let lp = heme_regex::fast_lit_pair_new(nv);
if let Some(max_add) = fast_lit_spare_max(data.len() as u64, hit, lp.m, rv.len() as u64) {
fast_end_all(st, data);
return FastChunkOut::Slab(fast_lit_replace_slab(data, hit, nv, rv, lp, slab, max_add));
}
}
}
}
}
}
let matched: bool = match prog.instrs[0].op {
Op::Subst(subst_id) => fast_literal_stage_if_match(data, prog, subst_id, stage),
_ => false,
};
fast_end_all(st, data);
if !matched {
if stage.is_empty() {
return FastChunkOut::Passthrough;
}
rt::push_bytes(stage, data);
}
return FastChunkOut::Stage;
}
let mut src_is_buf: bool = false;
let mut buf_i: u64 = 0;
let mut wrote_stage: bool = false;
let mut k: u64 = 0;
while k < n {
let ins: Instr = prog.instrs[k as usize];
let is_last: bool = k + 1 == n;
match ins.op {
Op::Subst(subst_id) => {
if !src_is_buf {
if is_last {
if fast_literal_stage_if_match(data, prog, subst_id, stage) {
wrote_stage = true;
}
} else {
buf_a.clear();
if fast_literal_stage_if_match(data, prog, subst_id, buf_a) {
src_is_buf = true;
buf_i = 0;
}
}
} else if is_last {
let cur_matched: bool = if buf_i == 0 {
fast_literal_stage_if_match(buf_a, prog, subst_id, stage)
} else {
fast_literal_stage_if_match(buf_b, prog, subst_id, stage)
};
if cur_matched {
wrote_stage = true;
}
} else if buf_i == 0 {
if !fast_literal_stage_try_inplace(buf_a, prog, subst_id) {
buf_b.clear();
if fast_literal_stage_if_match(buf_a, prog, subst_id, buf_b) {
buf_i = 1;
}
}
} else {
if !fast_literal_stage_try_inplace(buf_b, prog, subst_id) {
buf_a.clear();
if fast_literal_stage_if_match(buf_b, prog, subst_id, buf_a) {
buf_i = 0;
}
}
}
},
_ => {},
}
k += 1;
}
fast_end_all(st, data);
if wrote_stage {
return FastChunkOut::Stage;
}
if !src_is_buf {
if stage.is_empty() {
return FastChunkOut::Passthrough;
}
rt::push_bytes(stage, data);
} else if buf_i == 0 {
rt::push_bytes(stage, buf_a);
} else {
rt::push_bytes(stage, buf_b);
}
FastChunkOut::Stage
}

/// Replaces every non-overlapping `needle` in `src` with `repl`, appending to `dst`; false and
/// `dst` untouched when `src` does not contain `needle` (the line stays zero-copy).
pub(crate) fn fast_literal_into_if_match(src: &[u8], needle: &[u8], repl: &[u8], dst: &mut Bytes) -> bool {
if needle.is_empty() {
return false;
}
let hit: u64 = if needle.len() == 1 {
rt::bytes::find_byte(src, 0, src.len() as u64, needle[0])
} else {
rt::bytes::find(src, 0, src.len() as u64, needle)
};
if hit >= src.len() as u64 {
return false;
}
let lp = heme_regex::fast_lit_pair_new(needle);
fast_lit_replace_bytes(src, hit, needle, repl, lp, dst);
true
}

/// 1-byte to 1-byte in-place substitution: 64 bytes per iteration via 2x `u8x32`.
pub(crate) fn fast_replace_byte_inplace(buf: &mut [u8], pat: u8, rep: u8) {
let n: u64 = buf.len() as u64;
let rep_v: U8x32 = U8x32::splat(rep);
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let w0_: &[_; 64] = rt::window(buf, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
let r0: U8x32 = v0.eq(U8x32::splat(pat)).select(rep_v, v0);
let r1: U8x32 = v1.eq(U8x32::splat(pat)).select(rep_v, v1);
r0.store(buf, at as usize);
r1.store(buf, at.wrapping_add(32) as usize);
at = at.wrapping_add(64);
}
while at < n {
if buf[at as usize] == pat {
buf[at as usize] = rep;
}
at = at.wrapping_add(1);
}
}

/// 1-byte to 1-byte substitution buffered in 4 KiB L1 stack blocks (amortizes `push_bytes` and `vzeroupper`).
pub(crate) fn fast_replace_byte_block(src: &[u8], pat: u8, rep: u8, dst: &mut Bytes) {
let n: u64 = src.len() as u64;
bytes_reserve(dst, n);
let rep_v: U8x32 = U8x32::splat(rep);
let mut block: [u8; 4096] = [0u8; 4096];
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 4096 {
let w = &src[at as usize..at.wrapping_add(4096) as usize];
let mut j: u64 = 0;
while j < 4096 {
let w1_: &[_; 64] = rt::window(w, j);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
v0.eq(U8x32::splat(pat)).select(rep_v, v0).store(&mut block, j as usize);
v1.eq(U8x32::splat(pat)).select(rep_v, v1).store(&mut block, j.wrapping_add(32) as usize);
j = j.wrapping_add(64);
}
rt::push_bytes(dst, &block);
at = at.wrapping_add(4096);
}
let rem: u64 = n.wrapping_sub(at);
if rem > 0 {
let mut j: u64 = 0;
while rem.wrapping_sub(j) >= 64 {
let v0: U8x32 = U8x32::load(src, at.wrapping_add(j) as usize);
let v1: U8x32 = U8x32::load(src, at.wrapping_add(j).wrapping_add(32) as usize);
v0.eq(U8x32::splat(pat)).select(rep_v, v0).store(&mut block, j as usize);
v1.eq(U8x32::splat(pat)).select(rep_v, v1).store(&mut block, j.wrapping_add(32) as usize);
j = j.wrapping_add(64);
}
while j < rem {
let b: u8 = src[at.wrapping_add(j) as usize];
block[j as usize] = if b == pat {
rep
} else {
b
};
j = j.wrapping_add(1);
}
rt::push_bytes(dst, &block[..rem as usize]);
}
}

/// 1-byte to 1-byte substitution: 2x `u8x32` load/compare/select/store.
pub(crate) fn fast_replace_byte(src: &[u8], pat: u8, rep: u8, dst: &mut Bytes) {
if pat == rep {
rt::push_bytes(dst, src);
return;
}
let n: u64 = src.len() as u64;
if n >= FAST_BLOCK_MIN {
fast_replace_byte_block(src, pat, rep, dst);
return;
}
let rep_v: U8x32 = U8x32::splat(rep);
let mut block: [u8; 64] = [0u8; 64];
let mut at: u64 = 0;
while n.wrapping_sub(at) >= 64 {
let w2_: &[_; 64] = rt::window(src, at);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
v0.eq(U8x32::splat(pat)).select(rep_v, v0).store(&mut block, 0);
v1.eq(U8x32::splat(pat)).select(rep_v, v1).store(&mut block, 32);
rt::push_bytes(dst, &block);
at = at.wrapping_add(64);
}
let rem: u64 = n.wrapping_sub(at);
if rem > 0 {
let mut j: u64 = 0;
while j < rem {
let b: u8 = src[at.wrapping_add(j) as usize];
block[j as usize] = if b == pat {
rep
} else {
b
};
j = j.wrapping_add(1);
}
rt::push_bytes(dst, &block[..rem as usize]);
}
}
