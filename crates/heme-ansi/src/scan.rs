//! `pkg/ansi/scan.blood`.
use crate::*;

/// Stack staging capacity (bytes) for `strip_into_staged`, leaving 64 bytes of slack past
/// `STAGE_FLUSH` so a 32-byte chunk can emit branchless overlapping 32-byte wild stores.
pub(crate) const STAGE_FLUSH: u64 = 1984;

/// L1-friendly tile size (bytes) for scanning and copying large plain prefixes in `strip_into`.
pub(crate) const PLAIN_TILE: u64 = 16384;

/// Whether `c` is a UTF-8 continuation byte for a C1 control (`0x80..=0x9F`).
#[inline(always)]
pub(crate) fn is_c1_trail(c: u8) -> bool {
(c & 0xE0) == 0x80
}

/// Whether `c` is a CSI parameter or intermediate byte (`0x20..=0x3F`).
#[inline(always)]
pub(crate) fn is_csi_param(c: u8) -> bool {
c.wrapping_sub(0x20) <= 0x1F
}

/// Whether `c` is a CSI final byte (`0x40..=0x7E`).
#[inline(always)]
pub(crate) fn is_csi_final(c: u8) -> bool {
c.wrapping_sub(0x40) <= 0x3E
}

/// Whether `c` is a VT500 cancel byte (`CAN` `0x18` or `SUB` `0x1A`).
#[inline(always)]
pub(crate) fn is_cancel(c: u8) -> bool {
(c & 0xFD) == 0x18
}

/// Whether `b[at]` starts an ESC or UTF-8 C1 control within `b[..end]` (`at < end <= b.len()`).
#[inline(always)]
pub(crate) fn is_ctrl_at(b: &[u8], at: u64, end: u64) -> bool {
let c: u8 = b[at as usize];
c == 0x1B || (c == 0xC2 && end.wrapping_sub(at) >= 2 && is_c1_trail(b[at.wrapping_add(1) as usize]))
}

/// Control-string `Pending` state for a normalized introducer byte (`0x40..=0x5F`), or `.None`.
#[inline(always)]
pub(crate) fn string_pending_for(code: u8) -> Pending {
match code {
b']' => Pending::Osc,
b'P' | b'X' | b'^' | b'_' => Pending::UntilSt,
_ => Pending::None,
}
}

/// Raw 32-lane mask of candidate control lead bytes (`0x1B` or `0xC2`).
#[inline(always)]
pub(crate) fn raw_ctrl_mask32(v: U8x32) -> u32 {
(v.eq(U8x32::splat(0x1Bu8)) | v.eq(U8x32::splat(0xC2u8))).bitmask()
}

/// Raw 16-lane mask of candidate control lead bytes (`0x1B` or `0xC2`).
#[inline(always)]
pub(crate) fn raw_ctrl_mask16(v: U8x16) -> u32 {
(v.eq(U8x16::splat(0x1Bu8)) | v.eq(U8x16::splat(0xC2u8))).bitmask()
}

/// SWAR 8-byte high-bit mask flagging lanes equal to `0x1B` or `0xC2`.
#[inline(always)]
pub(crate) fn swar_ctrl_mask(w: u64) -> u64 {
let xe: u64 = w ^ 0x1B1B_1B1B_1B1B_1B1B;
let xc: u64 = w ^ 0xC2C2_C2C2_C2C2_C2C2;
(xe.wrapping_sub(0x0101_0101_0101_0101) & !xe & 0x8080_8080_8080_8080) | (xc.wrapping_sub(0x0101_0101_0101_0101) & !xc & 0x8080_8080_8080_8080)
}

/// Resolve `raw_ctrl_mask32` (with precomputed `m_c2 != 0`) at `b[at..at + 32]` into exact
/// ESC or UTF-8 C1 (`0xC2 0x80..=0x9F`) start positions within `b[..end]`.
#[inline(always)]
pub(crate) fn resolve_ctrl32_c2(b: &[u8], at: u64, end: u64, v: U8x32, raw: u32, m_c2: u32) -> u32 {
let m_esc: u32 = raw ^ m_c2;
let m_tr: u32 = (v & U8x32::splat(0xE0)).eq(U8x32::splat(0x80)).bitmask();
let edge: u32 = if (m_c2 & 0x8000_0000) != 0 && at.wrapping_add(32) < end && is_c1_trail(b[at.wrapping_add(32) as usize]) {
0x8000_0000
} else {
0
};
m_esc | (m_c2 & (m_tr >> 1u32)) | edge
}

/// Skip a standard CSI body starting at `body` (right after `ESC [` or `0xC2 0x9B`).
/// Kept scalar so the branch predictor speculates past short SGR lengths (`0m`, `31m`, `1;32m`)
/// without stalling the loop-carried index dependency on a SIMD movemask/tzcnt chain.
/// Returns `1 + end`, or `0` for embedded C0/DEL, CAN/SUB, ESC, or truncated sequences.
#[inline(always)]
pub(crate) fn try_csi_end_fast(b: &[u8], body: u64, n: u64) -> u64 {
let mut j: u64 = body;
while j < n && is_csi_param(b[j as usize]) {
j = j.wrapping_add(1);
}
if j < n && is_csi_final(b[j as usize]) {
return j.wrapping_add(2);
}
0
}

/// Out-of-line SIMD continuation for CSI bodies longer than 37 parameter bytes.
#[cold]
pub(crate) fn try_csi_end_long(b: &[u8], start: u64, n: u64) -> u64 {
if start >= n || n > b.len() as u64 {
return 0;
}
let mut j: u64 = start;
if n >= 32 {
let lim: u64 = n.wrapping_sub(32);
let me: U8x32 = U8x32::splat(0xE0);
let t2: U8x32 = U8x32::splat(0x20);
while j <= lim {
let non_p: u32 = !(U8x32::load(b, j as usize) & me).eq(t2).bitmask();
if non_p != 0 {
let p: u64 = j.wrapping_add(non_p.trailing_zeros() as u32 as u64);
return if is_csi_final(b[p as usize]) {
p.wrapping_add(2)
} else {
0
};
}
j = j.wrapping_add(32);
}
}
try_csi_end_fast(b, j, n)
}

/// Skip a standard CSI body when `body + 37 <= n <= b.len()`: scans up to 5 param bytes in scalar
/// (preserving branch-predictor speculation on `0m`/`31m`/`1;32m`), then scans 5..36 bytes
/// (e.g. `38;5;n`, `38;2;r;g;bm`) in one branchless 32-byte SIMD load.
#[inline(always)]
pub(crate) fn try_csi_end_fast32(b: &[u8], body: u64, n: u64) -> u64 {
let w = &b[body as usize..body.wrapping_add(37) as usize];
if !is_csi_param(w[0]) {
return if is_csi_final(w[0]) {
body.wrapping_add(2)
} else {
0
};
}
if !is_csi_param(w[1]) {
return if is_csi_final(w[1]) {
body.wrapping_add(3)
} else {
0
};
}
if !is_csi_param(w[2]) {
return if is_csi_final(w[2]) {
body.wrapping_add(4)
} else {
0
};
}
if !is_csi_param(w[3]) {
return if is_csi_final(w[3]) {
body.wrapping_add(5)
} else {
0
};
}
if !is_csi_param(w[4]) {
return if is_csi_final(w[4]) {
body.wrapping_add(6)
} else {
0
};
}
let v: U8x32 = U8x32::load(w, 5);
let non_p: u32 = !(v & U8x32::splat(0xE0)).eq(U8x32::splat(0x20)).bitmask();
if non_p != 0 {
let k: u64 = 5u64.wrapping_add(non_p.trailing_zeros() as u32 as u64);
return if is_csi_final(w[k as usize]) {
body.wrapping_add(k).wrapping_add(2)
} else {
0
};
}
try_csi_end_long(b, body.wrapping_add(37), n)
}

/// Out-of-line SIMD scan for `b[from..end]` (`end <= b.len()`). Uses a 256-byte (8x32) fast skip
/// for long plain runs and drops into a 32-byte loop with in-register C1 trail masking when
/// non-C1 `0xC2` bytes appear (such as Latin-1 UTF-8).
#[inline(never)]
pub(crate) fn find_control_far(b: &[u8], from: u64, end: u64) -> u64 {
if from >= end || end > b.len() as u64 {
return end;
}
let mut at: u64 = from;
if end >= 256 {
let lim256: u64 = end.wrapping_sub(256);
while at <= lim256 {
let w0_: &[_; 256] = rt::window(b, at);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
let v2: U8x32 = U8x32::load(w0_, 64);
let v3: U8x32 = U8x32::load(w0_, 96);
let v4: U8x32 = U8x32::load(w0_, 128);
let v5: U8x32 = U8x32::load(w0_, 160);
let v6: U8x32 = U8x32::load(w0_, 192);
let v7: U8x32 = U8x32::load(w0_, 224);
let m0: M8x32 = v0.eq(U8x32::splat(0x1Bu8)) | v0.eq(U8x32::splat(0xC2u8)) | v1.eq(U8x32::splat(0x1Bu8)) | v1.eq(U8x32::splat(0xC2u8));
let m1: M8x32 = v2.eq(U8x32::splat(0x1Bu8)) | v2.eq(U8x32::splat(0xC2u8)) | v3.eq(U8x32::splat(0x1Bu8)) | v3.eq(U8x32::splat(0xC2u8));
let m2: M8x32 = v4.eq(U8x32::splat(0x1Bu8)) | v4.eq(U8x32::splat(0xC2u8)) | v5.eq(U8x32::splat(0x1Bu8)) | v5.eq(U8x32::splat(0xC2u8));
let m3: M8x32 = v6.eq(U8x32::splat(0x1Bu8)) | v6.eq(U8x32::splat(0xC2u8)) | v7.eq(U8x32::splat(0x1Bu8)) | v7.eq(U8x32::splat(0xC2u8));
if ((m0 | m1) | (m2 | m3)).any() {
break;
}
at = at.wrapping_add(256);
}
if at == end {
return end;
}
}
if end >= 32 {
let lim32: u64 = end.wrapping_sub(32);
while at <= lim32 {
let v: U8x32 = U8x32::load(b, at as usize);
let raw: u32 = raw_ctrl_mask32(v);
if raw != 0 {
let tz: u64 = raw.trailing_zeros() as u32 as u64;
if b[at.wrapping_add(tz) as usize] == 0x1B {
return at.wrapping_add(tz);
}
if end.wrapping_sub(at) >= 64 {
return find_control_c2(b, at, end);
}
let m_c2: u32 = v.eq(U8x32::splat(0xC2u8)).bitmask();
let hit: u32 = resolve_ctrl32_c2(b, at, end, v, raw, m_c2);
if hit != 0 {
return at.wrapping_add(hit.trailing_zeros() as u32 as u64);
}
}
at = at.wrapping_add(32);
}
if at < end {
let v: U8x32 = U8x32::load(b, lim32 as usize);
let raw: u32 = raw_ctrl_mask32(v);
let shift: u32 = at.wrapping_sub(lim32) as u32;
if raw.wrapping_shr(shift) != 0 {
let m_c2: u32 = v.eq(U8x32::splat(0xC2u8)).bitmask();
let hit: u32 = u32::wrapping_shr((if m_c2 == 0 {
raw
} else {
resolve_ctrl32_c2(b, lim32, end, v, raw, m_c2)
}), shift);
if hit != 0 {
return at.wrapping_add(hit.trailing_zeros() as u32 as u64);
}
}
}
return end;
}
find_control_near_c2(b, at, end)
}

/// Branchless 128B/64B C1-aware scan entered only once a non-ESC `0xC2` byte is seen.
#[cold]
pub(crate) fn find_control_c2(b: &[u8], from: u64, end: u64) -> u64 {
if from >= end || end > b.len() as u64 {
return end;
}
let mut at: u64 = from;
let v_esc: U8x32 = U8x32::splat(0x1B);
let v_c2: U8x32 = U8x32::splat(0xC2);
let v_e0: U8x32 = U8x32::splat(0xE0);
let v_80: U8x32 = U8x32::splat(0x80);
let mut carry_c2: u64 = 0;
if end >= 128 {
let lim128: u64 = end.wrapping_sub(128);
while at <= lim128 {
let w1_: &[_; 128] = rt::window(b, at);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let v2: U8x32 = U8x32::load(w1_, 64);
let v3: U8x32 = U8x32::load(w1_, 96);
let ea: u32 = (v0.eq(v_esc) | v1.eq(v_esc) | v2.eq(v_esc) | v3.eq(v_esc)).bitmask();
let c2_a: u64 = v0.eq(v_c2).bitmask() as u64 | ((v1.eq(v_c2).bitmask() as u64) << 32u64);
let tr_a: u64 = (v0 & v_e0).eq(v_80).bitmask() as u64 | (((v1 & v_e0).eq(v_80).bitmask() as u64) << 32u64);
let c2_b: u64 = v2.eq(v_c2).bitmask() as u64 | ((v3.eq(v_c2).bitmask() as u64) << 32u64);
let tr_b: u64 = (v2 & v_e0).eq(v_80).bitmask() as u64 | (((v3 & v_e0).eq(v_80).bitmask() as u64) << 32u64);
if (ea as u64 | (tr_a & ((c2_a << 1u64) | carry_c2)) | (tr_b & ((c2_b << 1u64) | (c2_a >> 63u64)))) != 0 {
break;
}
carry_c2 = c2_b >> 63u64;
at = at.wrapping_add(128);
}
}
if end >= 64 {
let lim64: u64 = end.wrapping_sub(64);
while at <= lim64 {
let w2_: &[_; 64] = rt::window(b, at);
let v0: U8x32 = U8x32::load(w2_, 0);
let v1: U8x32 = U8x32::load(w2_, 32);
let ea: u32 = (v0.eq(v_esc) | v1.eq(v_esc)).bitmask();
let c2: u64 = v0.eq(v_c2).bitmask() as u64 | ((v1.eq(v_c2).bitmask() as u64) << 32u64);
let tr: u64 = (v0 & v_e0).eq(v_80).bitmask() as u64 | (((v1 & v_e0).eq(v_80).bitmask() as u64) << 32u64);
let c1_tr: u64 = tr & ((c2 << 1u64) | carry_c2);
if (ea as u64 | c1_tr) != 0 {
if (c1_tr & 1) != 0 {
return at.wrapping_sub(1);
}
let e: u64 = v0.eq(v_esc).bitmask() as u64 | ((v1.eq(v_esc).bitmask() as u64) << 32u64);
return at.wrapping_add((e | (c1_tr >> 1u64)).trailing_zeros() as u64);
}
carry_c2 = c2 >> 63u64;
at = at.wrapping_add(64);
}
}
if carry_c2 != 0 && at < end && is_c1_trail(b[at as usize]) {
return at.wrapping_sub(1);
}
find_control_near_c2(b, at, end)
}

/// Scalar C1-aware scan used when a `0xC2` byte appears in a `< 32`-byte tail.
#[cold]
pub(crate) fn find_control_near_c2(b: &[u8], from: u64, end: u64) -> u64 {
let mut at: u64 = from;
while at < end {
if is_ctrl_at(b, at, end) {
return at;
}
at = at.wrapping_add(1);
}
end
}

/// Compact inline short-range scan (`1 <= end - from < 32`, `end <= b.len()`).
#[inline(always)]
pub(crate) fn find_control_near(b: &[u8], from: u64, end: u64) -> u64 {
let rem: u64 = end.wrapping_sub(from);
if rem >= 16 {
let raw0: u32 = raw_ctrl_mask16(U8x16::load(b, from as usize));
if raw0 != 0 {
let tz0: u64 = raw0.trailing_zeros() as u32 as u64;
if b[from.wrapping_add(tz0) as usize] == 0x1B {
return from.wrapping_add(tz0);
}
return find_control_near_c2(b, from.wrapping_add(tz0), end);
}
let tail: u64 = end.wrapping_sub(16);
if tail > from {
let raw1: u32 = raw_ctrl_mask16(U8x16::load(b, tail as usize));
if raw1 != 0 {
let tz1: u64 = raw1.trailing_zeros() as u32 as u64;
if b[tail.wrapping_add(tz1) as usize] == 0x1B {
return tail.wrapping_add(tz1);
}
return find_control_near_c2(b, tail.wrapping_add(tz1), end);
}
}
return end;
}
if rem >= 8 {
let m0: u64 = swar_ctrl_mask(load_u64_le(b, from));
if m0 != 0 {
let off0: u64 = m0.trailing_zeros() as u64 >> 3u64;
if b[from.wrapping_add(off0) as usize] == 0x1B {
return from.wrapping_add(off0);
}
return find_control_near_c2(b, from.wrapping_add(off0), end);
}
let tail: u64 = end.wrapping_sub(8);
if tail > from {
let m1: u64 = swar_ctrl_mask(load_u64_le(b, tail));
if m1 != 0 {
let off1: u64 = m1.trailing_zeros() as u64 >> 3u64;
if b[tail.wrapping_add(off1) as usize] == 0x1B {
return tail.wrapping_add(off1);
}
return find_control_near_c2(b, tail.wrapping_add(off1), end);
}
}
return end;
}
let mut at: u64 = from;
while at < end {
let c: u8 = b[at as usize];
if c == 0x1B {
return at;
}
if c == 0xC2 {
return find_control_near_c2(b, at, end);
}
at = at.wrapping_add(1);
}
end
}

/// Whether `b[at]` starts an ESC (`0x1B`) or UTF-8-encoded C1 (`0xC2 0x80..=0x9F`) control.
/// C0 controls other than ESC return `false`.
#[inline(always)]
pub fn is_control(b: &[u8], at: u64) -> bool {
let n: u64 = b.len() as u64;
at < n && is_ctrl_at(b, at, n)
}

/// Find an ESC or UTF-8 C1 control in `b[from..end]`, where `end = min(to, b.len())`.
/// Returns `end` when absent or when `from >= end` (empty or reversed range).
#[inline(always)]
pub fn find_control(b: &[u8], from: u64, to: u64) -> u64 {
let end: u64 = if to > b.len() as u64 {
b.len() as u64
} else {
to
};
if from >= end {
return end;
}
let rem: u64 = end.wrapping_sub(from);
if rem >= 32 {
let v: U8x32 = U8x32::load(b, from as usize);
let raw: u32 = raw_ctrl_mask32(v);
if raw != 0 {
let tz: u64 = raw.trailing_zeros() as u32 as u64;
if b[from.wrapping_add(tz) as usize] == 0x1B {
return from.wrapping_add(tz);
}
return find_control_far(b, from, end);
}
if rem <= 64 {
if rem == 32 {
return end;
}
let tail: u64 = end.wrapping_sub(32);
let raw1: u32 = raw_ctrl_mask32(U8x32::load(b, tail as usize));
if raw1 == 0 {
return end;
}
let tz1: u64 = raw1.trailing_zeros() as u32 as u64;
if b[tail.wrapping_add(tz1) as usize] == 0x1B {
return tail.wrapping_add(tz1);
}
return find_control_far(b, tail, end);
}
return find_control_far(b, from.wrapping_add(32), end);
}
find_control_near(b, from, end)
}

/// Only multi-line control strings (`Osc`, `UntilSt`) carry state across separate `strip_into`
/// calls; ESC and CSI sequences are not resumed across line-split calls, and splitting a two-byte
/// ST (`ESC \\` or `0xC2 0x9C`) across calls is outside this line-oriented contract (a trailing
/// `ESC` clears `Pending` so the next call's `\\` is kept, whereas a trailing `0xC2` stays inside
/// the pending string until a complete terminator or abort). OSC also accepts BEL.
#[derive(Clone, Copy, Debug)]
pub enum Pending {
None,
Osc,
UntilSt,
}

/// Resolve a control-string candidate byte at `p < n`; returns `1 + next_i` when the string ends
/// (clearing `pending`), or `0` for false-positive `0x19` or non-C1 `0xC2`.
#[inline(always)]
pub(crate) fn string_hit(b: &[u8], p: u64, n: u64, pending: &mut Pending) -> u64 {
let c: u8 = b[p as usize];
if c == 0x1B {
*pending = Pending::None;
if n.wrapping_sub(p) >= 2 && b[p.wrapping_add(1) as usize] == b'\\' {
return p.wrapping_add(3);
}
return p.wrapping_add(1);
}
if c != 0xC2 {
if c == 0x19 {
return 0;
}
// BEL (only masked when pending is .Osc), CAN (0x18), or SUB (0x1A).
*pending = Pending::None;
return p.wrapping_add(2);
}
if n.wrapping_sub(p) >= 2 && is_c1_trail(b[p.wrapping_add(1) as usize]) {
*pending = Pending::None;
if b[p.wrapping_add(1) as usize] == 0x9C {
return p.wrapping_add(3);
}
return p.wrapping_add(1);
}
0
}

/// 32-lane candidate mask for control-string termination/abort (`0x18..=0x1B`, `0xC2`, and `BEL` for OSC).
#[inline(always)]
pub(crate) fn str_mask32(v: U8x32, is_osc: bool) -> M8x32 {
let base: M8x32 = (v & U8x32::splat(0xFC)).eq(U8x32::splat(0x18)) | v.eq(U8x32::splat(0xC2));
if is_osc {
base | v.eq(U8x32::splat(0x07))
} else {
base
}
}

/// Inline control-string scanner used on `strip_into_staged` exit edges (avoids hoisting 4 YMM
/// constants into the CSI loop and avoids `vzeroupper`/`string_end` call overhead on OSC/DCS).
#[inline(always)]
pub(crate) fn scan_str_inline(b: &[u8], start: u64, n: u64, state: Pending, pending: &mut Pending) -> u64 {
let is_osc: bool = matches!(state, Pending::Osc);
let mut j: u64 = start;
if n >= 32 {
let lim32: u64 = n.wrapping_sub(32);
while j <= lim32 {
let om: u32 = str_mask32(U8x32::load(b, j as usize), is_osc).bitmask();
if om != 0 {
let op: u64 = j.wrapping_add(om.trailing_zeros() as u32 as u64);
let oc: u8 = b[op as usize];
if is_osc && oc == 0x07 {
return op.wrapping_add(1);
}
if oc == 0x1B && op.wrapping_add(1) < n && b[op.wrapping_add(1) as usize] == b'\\' {
return op.wrapping_add(2);
}
*pending = state;
return string_end(b, op, pending);
}
j = j.wrapping_add(32);
}
}
*pending = state;
string_end(b, j, pending)
}

/// Advance past a control-string body starting at `start`, updating `pending` to `.None` when a
/// terminator (`BEL` for `Osc`, `ESC \\`, or C1 `ST` `0xC2 0x9C`) or abort (`CAN`, `SUB`, bare
/// `ESC`, or another C1 control) is reached. Returns `b.len()` if the string stays open past EOF.
pub(crate) fn string_end(b: &[u8], start: u64, pending: &mut Pending) -> u64 {
let n: u64 = b.len() as u64;
let mut i: u64 = start;
let bel: u8 = if matches!(*pending, Pending::Osc) {
0x07
} else {
0x1B
};
if i < n && n >= 32 {
let lim32: u64 = n.wrapping_sub(32);
let mask_fc: U8x32 = U8x32::splat(0xFC);
let tag_18: U8x32 = U8x32::splat(0x18);
let v_c2: U8x32 = U8x32::splat(0xC2);
let v_bel: U8x32 = U8x32::splat(bel);
while i <= lim32 {
let v: U8x32 = U8x32::load(b, i as usize);
let mut m: u32 = ((v & mask_fc).eq(tag_18) | v.eq(v_c2) | v.eq(v_bel)).bitmask();
if m != 0 {
loop {
let p: u64 = i.wrapping_add(m.trailing_zeros() as u32 as u64);
let done: u64 = string_hit(b, p, n, pending);
if done != 0 {
return done.wrapping_sub(1);
}
m &= m.wrapping_sub(1);
if m == 0 {
break;
}
}
}
i = i.wrapping_add(32);
}
}
if i < n && n.wrapping_sub(i) >= 16 {
let v: U8x16 = U8x16::load(b, i as usize);
let mask_fc: U8x16 = U8x16::splat(0xFC);
let tag_18: U8x16 = U8x16::splat(0x18);
let mut m: u32 = ((v & mask_fc).eq(tag_18) | v.eq(U8x16::splat(0xC2u8)) | v.eq(U8x16::splat(bel))).bitmask();
while m != 0 {
let p: u64 = i.wrapping_add(m.trailing_zeros() as u32 as u64);
let done: u64 = string_hit(b, p, n, pending);
if done != 0 {
return done.wrapping_sub(1);
}
m &= m.wrapping_sub(1);
}
i = i.wrapping_add(16);
}
while i < n {
let c: u8 = b[i as usize];
if (c & 0xFC) == 0x18 || c == 0xC2 || c == bel {
let done: u64 = string_hit(b, i, n, pending);
if done != 0 {
return done.wrapping_sub(1);
}
}
i = i.wrapping_add(1);
}
i
}

/// Classification returned by `scan_ctrl` so `strip_seq_slow_dst` can enforce `Strip.KeepPairs`.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ScanKind {
Drop,
Pair,
OpenIntermediate,
CancelledIntermediate,
}

/// First closing link delimiter in `0x20..=0x2F` (`)`, `"`, `'`) inside `b[from..min(to, b.len())]`,
/// or the clamped endpoint when absent.
pub(crate) fn find_link_closer(b: &[u8], from: u64, to: u64) -> u64 {
let end: u64 = if to > b.len() as u64 {
b.len() as u64
} else {
to
};
if from < end && end.wrapping_sub(from) >= 24 {
return rt::bytes::find_byte3(b, from, end, b')', b'"', b'\'');
}
let mut i: u64 = from;
while i < end {
let c: u8 = b[i as usize];
if c == b')' || c == b'"' || c == b'\'' {
return i;
}
i = i.wrapping_add(1);
}
end
}

/// Non-NUL C0 bytes (other than CAN, SUB, and ESC) executed inline by VT500/xterm during
/// ESC, ESC-intermediate, and CSI states.
#[inline(always)]
pub(crate) fn is_c0_executed(c: u8) -> bool {
c.wrapping_sub(0x01) <= 0x1E && !is_cancel(c) && c != 0x1B
}

/// C0 bytes (other than CAN, SUB, and ESC) and DEL do not exit VT500/xterm ESC, ESC-intermediate,
/// or CSI states: NUL and DEL are ignored, while other non-abort C0 bytes execute inline.
#[inline(always)]
pub(crate) fn is_seq_embedded(c: u8) -> bool {
c == 0x00 || c == 0x7F || is_c0_executed(c)
}

/// Append VT500-executed non-NUL C0 bytes from `b[from..to]` to `dst`.
pub(crate) fn push_executed_c0(b: &[u8], from: u64, to: u64, dst: &mut Bytes) {
let mut i: u64 = from;
while i < to {
if is_c0_executed(b[i as usize]) {
rt::push_byte(dst, b[i as usize]);
}
i = i.wrapping_add(1);
}
}

/// Append retained bytes from an incomplete or cancelled intermediate run, dropping ignored NUL/DEL.
pub(crate) fn push_kept_intermediate(b: &[u8], from: u64, to: u64, dst: &mut Bytes) {
let mut i: u64 = from;
while i < to {
let c: u8 = b[i as usize];
if c != 0x00 && c != 0x7F {
rt::push_byte(dst, c);
}
i = i.wrapping_add(1);
}
}

/// Emit `U+FFFD` (`EF BF BD`) to `dst` without constructing a `str`.
#[inline(always)]
pub(crate) fn push_fffd(dst: &mut Bytes) {
rt::push_bytes(dst, &0xBFEFu16.to_le_bytes());
rt::push_byte(dst, 0xBD);
}

/// Emit `b[from..at]` (`from < at`), replacing a trailing stray `0xC2` immediately preceding a
/// control (`has_ctrl`) with `U+FFFD` so stripping the control cannot fuse `0xC2` with a later byte.
#[inline(always)]
pub(crate) fn push_run_guard_c2(b: &[u8], from: u64, at: u64, has_ctrl: bool, dst: &mut Bytes) {
if has_ctrl && b[(at - 1) as usize] == 0xC2 {
if at - 1 > from {
rt::push_bytes(dst, &b[from as usize..(at - 1) as usize]);
}
push_fffd(dst);
} else {
rt::push_bytes(dst, &b[from as usize..at as usize]);
}
}

/// Append `src[0..count]` (`count <= 32`) inline via `Bytes.push_u64_le`/`push_u32_le`/
/// `push_u16_le`/`push_byte`, bypassing `Bytes.push_bytes` + `memcpy@plt` for tiny slices.
#[inline(always)]
pub(crate) fn push_tiny(dst: &mut Bytes, src: &[u8], count: u64) {
if count == 0 {
return;
}
let mut k: u64 = 0;
let mut r: u64 = count;
if r >= 16 {
rt::push_bytes(dst, &load_u64_le(src, k).to_le_bytes());
rt::push_bytes(dst, &load_u64_le(src, k.wrapping_add(8)).to_le_bytes());
k = k.wrapping_add(16);
r = r.wrapping_sub(16);
if r == 0 {
return;
}
if r >= 16 {
rt::push_bytes(dst, &load_u64_le(src, k).to_le_bytes());
rt::push_bytes(dst, &load_u64_le(src, k.wrapping_add(8)).to_le_bytes());
k = k.wrapping_add(16);
r = r.wrapping_sub(16);
}
if r == 0 {
return;
}
}
if r >= 8 {
rt::push_bytes(dst, &load_u64_le(src, k).to_le_bytes());
k = k.wrapping_add(8);
r = r.wrapping_sub(8);
}
if r >= 4 {
rt::push_bytes(dst, &load_u32_le(src, k).to_le_bytes());
k = k.wrapping_add(4);
r = r.wrapping_sub(4);
}
if r >= 2 {
rt::push_bytes(dst, &load_u16_le(src, k).to_le_bytes());
k = k.wrapping_add(2);
r = r.wrapping_sub(2);
}
if r != 0 {
rt::push_byte(dst, src[k as usize]);
}
}

/// Return `(end, kind, c0_end)` for the control starting at `at` (caller guarantees `is_control(b, at)`).
#[inline(always)]
pub(crate) fn scan_ctrl(b: &[u8], at: u64, pending: &mut Pending) -> (u64, ScanKind, u64) {
let n: u64 = b.len() as u64;
if n.wrapping_sub(at) < 2 {
return (n, ScanKind::Drop, 0);
}
// In VT500 escape state, C0 (except CAN/SUB/ESC) and DEL precede introducer dispatch.
let mut first_b: u64 = at.wrapping_add(1);
let is_c1: bool = b[at as usize] == 0xC2;
let mut saw_c0: bool = false;
if !is_c1 {
while first_b < n && is_seq_embedded(b[first_b as usize]) {
if is_c0_executed(b[first_b as usize]) {
saw_c0 = true;
}
first_b = first_b.wrapping_add(1);
}
if first_b >= n {
return (n, ScanKind::Drop, if saw_c0 {
n
} else {
0
});
}
let fb: u8 = b[first_b as usize];
if is_cancel(fb) {
return (first_b.wrapping_add(1), ScanKind::Drop, if saw_c0 {
first_b
} else {
0
});
}
}
// C1 U+0080..U+009F corresponds to ESC followed by 0x40..0x5F.
let code: u8 = if is_c1 {
b[at.wrapping_add(1) as usize].wrapping_sub(0x40)
} else {
b[first_b as usize]
};
let body: u64 = if is_c1 {
at.wrapping_add(2)
} else {
first_b.wrapping_add(1)
};
if code == b'[' {
let mut i: u64 = body;
// Per VT500/xterm, C0 (except CAN/SUB/ESC) and DEL stay in CSI; CAN/SUB abort it.
while i < n {
let c: u8 = b[i as usize];
if is_csi_param(c) {
i = i.wrapping_add(1);
} else if is_seq_embedded(c) {
if is_c0_executed(c) {
saw_c0 = true;
}
i = i.wrapping_add(1);
} else {
break;
}
}
let c0_lim: u64 = if saw_c0 {
i
} else {
0
};
if i < n {
let c: u8 = b[i as usize];
if is_csi_final(c) || is_cancel(c) {
i = i.wrapping_add(1);
}
}
return (i, ScanKind::Drop, c0_lim);
}
let sp: Pending = string_pending_for(code);
if !matches!(sp, Pending::None) {
*pending = sp;
return (string_end(b, body, pending), ScanKind::Drop, if saw_c0 {
first_b
} else {
0
});
}
if is_c1 {
return (at.wrapping_add(2), ScanKind::Drop, 0);
}
// ESC, zero or more intermediate/embedded bytes, then a final (per VT500/xterm). Leave
// another ESC or a UTF-8 lead byte for the caller; CAN/SUB cancel and are consumed.
let mut i: u64 = first_b;
let mut saw_inter: bool = false;
while i < n {
let c: u8 = b[i as usize];
if c.wrapping_sub(0x20) <= 0x0F {
saw_inter = true;
i = i.wrapping_add(1);
} else if is_seq_embedded(c) {
if is_c0_executed(c) {
saw_c0 = true;
}
i = i.wrapping_add(1);
} else {
break;
}
}
let c0_lim: u64 = if saw_c0 {
i
} else {
0
};
if i < n && b[i as usize].wrapping_sub(0x30) <= 0x4E {
if i == at.wrapping_add(1) && !saw_inter {
return (i.wrapping_add(1), ScanKind::Pair, 0);
}
return (i.wrapping_add(1), ScanKind::Drop, c0_lim);
}
if i < n && is_cancel(b[i as usize]) {
if saw_inter {
return (i.wrapping_add(1), ScanKind::CancelledIntermediate, c0_lim);
}
return (i.wrapping_add(1), ScanKind::Drop, c0_lim);
}
if saw_inter {
return (i, ScanKind::OpenIntermediate, c0_lim);
}
(i, ScanKind::Drop, c0_lim)
}

/// Out-of-line slow path for `sequence_end` returning only the end offset (avoids sret tuple).
#[cold]
pub(crate) fn sequence_end_slow(b: &[u8], at: u64) -> u64 {
let mut pending: Pending = Pending::None;
let (end, _, _) = scan_ctrl(b, at, &mut pending);
end
}

/// End of the ESC or C1 sequence at this offset (spanning any embedded C0/DEL bytes through the
/// terminating or abort byte so callers do not re-enter literal text mid-sequence), or `at` itself
/// for ordinary text. Use `strip_into` to retain VT500-executed non-NUL C0 bytes inside ESC/CSI.
#[inline(always)]
pub fn sequence_end(b: &[u8], at: u64) -> u64 {
let n: u64 = b.len() as u64;
if at >= n {
return at;
}
let c: u8 = b[at as usize];
if c == 0x1B {
if n.wrapping_sub(at) >= 2 {
let code: u8 = b[at.wrapping_add(1) as usize];
if code == b'[' {
let end_p1: u64 = try_csi_end_fast(b, at.wrapping_add(2), n);
if end_p1 != 0 {
return end_p1.wrapping_sub(1);
}
} else {
let mut p: Pending = string_pending_for(code);
if !matches!(p, Pending::None) {
return string_end(b, at.wrapping_add(2), &mut p);
}
if code.wrapping_sub(0x30) <= 0x4E {
return at.wrapping_add(2);
}
}
}
return sequence_end_slow(b, at);
}
if c == 0xC2 && n.wrapping_sub(at) >= 2 && is_c1_trail(b[at.wrapping_add(1) as usize]) {
return sequence_end_slow(b, at);
}
at
}

/// Controls how `strip_into` handles two-byte `ESC` + final pairs.
/// In `KeepPairs`, two-byte `ESC` + final pairs are retained for a downstream
/// markup parser, while complete multi-byte `ESC` + intermediate + final
/// sequences (per ECMA-35, e.g. `ESC ) SP m`) are still stripped. An incomplete
/// intermediate run (at EOF, before a non-final byte, or cancelled by CAN/SUB) drops `ESC`, any
/// trailing CAN/SUB, and any
/// leading non-delimiter intermediates, retaining any suffix starting at a
/// closing link delimiter (`)`, `"`, `'`) so an unterminated run cannot lose
/// that delimiter or leave a bare `ESC` to fuse with later text.
#[derive(Clone, Copy, Debug)]
pub enum Strip {
All,
KeepPairs,
}

/// Emit a scanned control sequence's retained bytes directly into `dst` and return `end`.
#[cold]
pub(crate) fn strip_seq_slow_dst(b: &[u8], at: u64, pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) -> u64 {
let (end, kind, c0_end) = scan_ctrl(b, at, pending);
if keep_pairs {
match kind {
ScanKind::Pair => rt::push_bytes(dst, &b[at as usize..end as usize]),
ScanKind::OpenIntermediate | ScanKind::CancelledIntermediate => {
let body_end: u64 = if matches!(kind, ScanKind::CancelledIntermediate) {
end.wrapping_sub(1)
} else {
end
};
let keep: u64 = find_link_closer(b, at.wrapping_add(1), body_end);
if c0_end > at.wrapping_add(1) {
let lim: u64 = if c0_end < keep {
c0_end
} else {
keep
};
push_executed_c0(b, at.wrapping_add(1), lim, dst);
}
if keep < body_end {
push_kept_intermediate(b, keep, body_end, dst);
}
},
ScanKind::Drop => if c0_end > at.wrapping_add(1) {
push_executed_c0(b, at.wrapping_add(1), c0_end, dst);
},
}
} else if c0_end > at.wrapping_add(1) {
push_executed_c0(b, at.wrapping_add(1), c0_end, dst);
}
end
}

/// Fast zero-output dispatch for standard 7-bit or C1 CSI, control strings (`OSC`/`DCS`/`SOS`/
/// `PM`/`APC`), 2-byte C1 controls, and 2-byte ESC pairs when `!keep_pairs`. Returns `1 + next_i` when handled with no
/// output, or `0` when the caller must flush and invoke `strip_seq_slow_dst`.
#[inline(always)]
pub(crate) fn try_skip_ctrl_no_emit(b: &[u8], at: u64, n: u64, keep_pairs: bool, pending: &mut Pending) -> u64 {
if n.wrapping_sub(at) < 2 {
return n.wrapping_add(1);
}
let lead: u8 = b[at as usize];
let code: u8 = if lead == 0xC2 {
b[at.wrapping_add(1) as usize].wrapping_sub(0x40)
} else {
b[at.wrapping_add(1) as usize]
};
if code == b'[' {
return try_csi_end_fast(b, at.wrapping_add(2), n);
}
let sp: Pending = string_pending_for(code);
if !matches!(sp, Pending::None) {
*pending = sp;
return string_end(b, at.wrapping_add(2), pending).wrapping_add(1);
}
if lead == 0xC2 || (!keep_pairs && code.wrapping_sub(0x30) <= 0x4E) {
return at.wrapping_add(3);
}
0
}

/// General fallback handling cross-call trailing `0xC2` guard (when `dst` ends with `0xC2` on entry).
#[cold]
pub(crate) fn strip_into_general(b: &[u8], start: u64, pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) {
let n: u64 = b.len() as u64;
let mut i: u64 = start;
while i < n {
let at: u64 = find_control(b, i, n);
if i < at && is_c1_trail(b[i as usize]) {
let dn: u64 = dst.len() as u64;
if dn > 0 && dst[dn.wrapping_sub(1) as usize] == 0xC2 {
dst.truncate(dn.wrapping_sub(1) as usize);
push_fffd(dst);
}
}
if i < at {
push_run_guard_c2(b, i, at, at < n, dst);
}
if at == n {
return;
}
i = strip_seq_slow_dst(b, at, pending, keep_pairs, dst);
}
}

/// Shared stack-buffered strip loop for callers providing `tmp` with `tmp.len() >= b.len()`.
/// Safe for overlapping 32-byte tail stores because `wpos <= s` throughout, so `n - s >= 32`
/// implies `tmp.len() - wpos >= 32`. Returns the uncommitted tail length in `tmp[0..wpos]`.
#[inline(always)]
pub(crate) fn strip_into_scratch(b: &[u8], first: u64, pending: &mut Pending, keep_pairs: bool, tmp: &mut [u8], dst: &mut Bytes) -> u64 {
let n: u64 = b.len() as u64;
let mut wpos: u64 = 0;
let mut at: u64 = first;
let mut i: u64 = 0;
loop {
if at > i {
let has_stray: bool = at < n && b[at.wrapping_sub(1) as usize] == 0xC2;
let copy_end: u64 = if has_stray {
at.wrapping_sub(1)
} else {
at
};
let mut s: u64 = i;
while copy_end.wrapping_sub(s) >= 32 {
U8x32::load(b, s as usize).store(tmp, wpos as usize);
wpos = wpos.wrapping_add(32);
s = s.wrapping_add(32);
}
let rem: u64 = copy_end.wrapping_sub(s);
if rem > 0 {
if n.wrapping_sub(s) >= 32 {
U8x32::load(b, s as usize).store(tmp, wpos as usize);
} else {
let _ = copy_into(&mut tmp[wpos as usize..wpos.wrapping_add(rem) as usize], &b[s as usize..s.wrapping_add(rem) as usize]);
}
wpos = wpos.wrapping_add(rem);
}
if has_stray {
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
push_fffd(dst);
}
}
if at >= n {
break;
}
if b[at as usize] == 0x1B && n.wrapping_sub(at) >= 2 && b[at.wrapping_add(1) as usize] == b'[' {
let end_p1: u64 = try_csi_end_fast(b, at.wrapping_add(2), n);
if end_p1 != 0 {
i = end_p1.wrapping_sub(1);
if i >= n {
break;
}
at = find_control(b, i, n);
continue;
}
}
let next_p1: u64 = try_skip_ctrl_no_emit(b, at, n, keep_pairs, pending);
if next_p1 != 0 {
i = next_p1.wrapping_sub(1);
} else {
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
i = strip_seq_slow_dst(b, at, pending, keep_pairs, dst);
}
if i >= n {
break;
}
at = find_control(b, i, n);
}
wpos
}

/// Fast path for `n <= 64` with at least one control at `first < n`: stages into a 64-byte stack
/// buffer (2 vector zero stores) and commits once via `push_tiny` (`<= 32` B) or `dst.push_bytes`.
pub(crate) fn strip_into_tiny(b: &[u8], first: u64, pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) {
let mut tmp: [u8; 64] = [0u8; 64];
let wpos: u64 = strip_into_scratch(b, first, pending, keep_pairs, &mut tmp[..64], dst);
if wpos > 0 {
if wpos <= 32 {
push_tiny(dst, &tmp, wpos);
} else {
rt::push_bytes(dst, &tmp[..wpos as usize]);
}
}
}

/// Fast path for `65 <= n <= 256` (e.g. single log lines) with a control at `first < n`.
#[inline(never)]
pub(crate) fn strip_into_line(b: &[u8], first: u64, pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) {
let mut tmp: [u8; 288] = [0u8; 288];
let wpos: u64 = strip_into_scratch(b, first, pending, keep_pairs, &mut tmp[..288], dst);
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
}
}

/// Strip `b[emit_from..n]` where `first < n` is the first control at or after `emit_from`.
/// Stages output in a 2 KiB stack buffer with branchless 32-byte wild stores (no per-run `Bytes`
/// length/null/COW checks) and flushes directly to `dst` every ~2 KiB.
#[inline(never)]
pub(crate) fn strip_into_staged(b: &[u8], emit_from: u64, first: u64, pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) {
let n: u64 = b.len() as u64;
if first > emit_from {
push_run_guard_c2(b, emit_from, first, true, dst);
}
let mut tmp: [u8; 2048] = [0u8; 2048];
let mut wpos: u64 = 0;
let mut i: u64 = first;
let init_p1: u64 = try_skip_ctrl_no_emit(b, i, n, keep_pairs, pending);
if init_p1 != 0 {
i = init_p1.wrapping_sub(1);
} else {
i = strip_seq_slow_dst(b, i, pending, keep_pairs, dst);
}
if n >= 72 {
let lim72: u64 = n.wrapping_sub(72);
while i <= lim72 {
if wpos > STAGE_FLUSH {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
let base: u64 = i;
let chunk_end: u64 = base.wrapping_add(32);
let v: U8x32 = U8x32::load(b, base as usize);
let raw: u32 = raw_ctrl_mask32(v);
let tz0: u64 = raw.trailing_zeros() as u32 as u64;
v.store(&mut tmp, wpos as usize);
wpos = wpos.wrapping_add(tz0);
if raw == 0 {
i = chunk_end;
if n >= 128 {
let lim128: u64 = n.wrapping_sub(128);
while i <= lim128 && wpos <= 1920 {
let w3_: &[_; 128] = rt::window(b, i);
let v0: U8x32 = U8x32::load(w3_, 0);
let v1: U8x32 = U8x32::load(w3_, 32);
let v2: U8x32 = U8x32::load(w3_, 64);
let v3: U8x32 = U8x32::load(w3_, 96);
let m0: M8x32 = v0.eq(U8x32::splat(0x1Bu8)) | v0.eq(U8x32::splat(0xC2u8)) | v1.eq(U8x32::splat(0x1Bu8)) | v1.eq(U8x32::splat(0xC2u8));
let m1: M8x32 = v2.eq(U8x32::splat(0x1Bu8)) | v2.eq(U8x32::splat(0xC2u8)) | v3.eq(U8x32::splat(0x1Bu8)) | v3.eq(U8x32::splat(0xC2u8));
if (m0 | m1).any() {
break;
}
v0.store(&mut tmp, wpos as usize);
v1.store(&mut tmp, wpos.wrapping_add(32) as usize);
v2.store(&mut tmp, wpos.wrapping_add(64) as usize);
v3.store(&mut tmp, wpos.wrapping_add(96) as usize);
wpos = wpos.wrapping_add(128);
i = i.wrapping_add(128);
}
}
continue;
}
let at0: u64 = base.wrapping_add(tz0);
if b[at0 as usize] == 0x1B {
let mut at: u64 = at0;
loop {
let code: u8 = b[at.wrapping_add(1) as usize];
let mut next_i: u64 = 0;
if code == b'[' {
let end_p1: u64 = try_csi_end_fast32(b, at.wrapping_add(2), n);
if end_p1 != 0 {
next_i = end_p1.wrapping_sub(1);
}
} else if code == b']' {
i = scan_str_inline(b, at.wrapping_add(2), n, Pending::Osc, pending);
break;
} else if code.wrapping_sub(0x30) <= 0x4E && matches!(string_pending_for(code), Pending::None) {
if keep_pairs {
tmp[wpos as usize] = 0x1B;
tmp[wpos.wrapping_add(1) as usize] = code;
wpos = wpos.wrapping_add(2);
}
next_i = at.wrapping_add(2);
} else if code.wrapping_sub(0x20) <= 0x0F {
let c2: u8 = b[at.wrapping_add(2) as usize];
if c2.wrapping_sub(0x30) <= 0x4E {
next_i = at.wrapping_add(3);
} else if !is_seq_embedded(c2) && c2.wrapping_sub(0x20) > 0x0F {
if keep_pairs && (code == b')' || code == b'"' || code == b'\'') {
tmp[wpos as usize] = code;
wpos = wpos.wrapping_add(1);
}
next_i = if is_cancel(c2) {
at.wrapping_add(3)
} else {
at.wrapping_add(2)
};
}
} else if code == 0x1B {
next_i = at.wrapping_add(1);
} else if !matches!(string_pending_for(code), Pending::None) {
i = scan_str_inline(b, at.wrapping_add(2), n, Pending::UntilSt, pending);
break;
}
if next_i == 0 {
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
i = strip_seq_slow_dst(b, at, pending, keep_pairs, dst);
break;
}
i = next_i;
if i >= chunk_end {
break;
}
let rem_mask: u32 = raw.wrapping_shr(i.wrapping_sub(base) as u32);
let tz: u64 = rem_mask.trailing_zeros() as u32 as u64;
let copy_len: u64 = if rem_mask == 0 {
chunk_end.wrapping_sub(i)
} else {
tz
};
U8x32::load(b, i as usize).store(&mut tmp, wpos as usize);
wpos = wpos.wrapping_add(copy_len);
if rem_mask == 0 {
i = chunk_end;
break;
}
at = i.wrapping_add(tz);
if b[at as usize] != 0x1B {
i = at;
break;
}
}
continue;
}
// First candidate is `0xC2`: rewind `tz0` and resolve via precomputed `m_c2`.
let m_c2: u32 = v.eq(U8x32::splat(0xC2u8)).bitmask();
let ctrl: u32 = resolve_ctrl32_c2(b, base, n, v, raw, m_c2);
if ctrl == 0 {
if (m_c2 & 0x8000_0000) != 0 && is_control(b, chunk_end) {
wpos = wpos.wrapping_sub(tz0).wrapping_add(31);
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
push_fffd(dst);
let np1: u64 = try_skip_ctrl_no_emit(b, chunk_end, n, keep_pairs, pending);
i = if np1 != 0 {
np1.wrapping_sub(1)
} else {
strip_seq_slow_dst(b, chunk_end, pending, keep_pairs, dst)
};
} else {
wpos = wpos.wrapping_sub(tz0).wrapping_add(32);
i = chunk_end;
}
continue;
}
let tz: u64 = ctrl.trailing_zeros() as u32 as u64;
let at: u64 = base.wrapping_add(tz);
if tz > 0 && (m_c2.wrapping_shr(tz.wrapping_sub(1) as u32) & 1) != 0 {
wpos = wpos.wrapping_sub(tz0).wrapping_add(tz).wrapping_sub(1);
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
push_fffd(dst);
} else {
wpos = wpos.wrapping_sub(tz0).wrapping_add(tz);
}
if b[at as usize] == 0x1B && b[at.wrapping_add(1) as usize] == b'[' {
let ep1: u64 = try_csi_end_fast32(b, at.wrapping_add(2), n);
if ep1 != 0 {
i = ep1.wrapping_sub(1);
continue;
}
}
let np1: u64 = try_skip_ctrl_no_emit(b, at, n, keep_pairs, pending);
if np1 != 0 {
i = np1.wrapping_sub(1);
} else {
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
wpos = 0;
}
i = strip_seq_slow_dst(b, at, pending, keep_pairs, dst);
}
}
}
if wpos > 0 {
rt::push_bytes(dst, &tmp[..wpos as usize]);
}
// Remaining tail (< 72 bytes).
while i < n {
let at: u64 = find_control(b, i, n);
if at > i {
push_run_guard_c2(b, i, at, at < n, dst);
}
if at >= n {
return;
}
let np1: u64 = try_skip_ctrl_no_emit(b, at, n, keep_pairs, pending);
if np1 != 0 {
i = np1.wrapping_sub(1);
} else {
i = strip_seq_slow_dst(b, at, pending, keep_pairs, dst);
}
}
}

/// Large-buffer path (`n > 32 KiB`): reserves once and scans/copies plain prefixes in 16 KiB
/// L1-resident tiles so the copy hits L1d instead of re-streaming the whole buffer from L2/L3.
#[inline(never)]
pub(crate) fn strip_into_large(b: &[u8], pending: &mut Pending, keep_pairs: bool, dst: &mut Bytes) {
let n: u64 = b.len() as u64;
bytes_reserve(dst, n);
let mut tile: u64 = 0;
while tile < n {
let rem: u64 = n.wrapping_sub(tile);
let mut tile_end: u64 = if rem > PLAIN_TILE {
tile.wrapping_add(PLAIN_TILE)
} else {
n
};
if tile_end < n {
while tile_end > tile && b[tile_end.wrapping_sub(1) as usize] == 0xC2 {
tile_end = tile_end.wrapping_sub(1);
}
if tile_end == tile {
// Entire tile is 0xC2 bytes; hold back the last two so a trailing 0xC2 before
// a C1 sequence (0xC2 0x9B) at tile + PLAIN_TILE is still replaced with U+FFFD.
let safe: u64 = tile.wrapping_add(PLAIN_TILE).wrapping_sub(2);
rt::push_bytes(dst, &b[tile as usize..safe as usize]);
tile = safe;
continue;
}
}
let first: u64 = find_control(b, tile, tile_end);
if first < tile_end {
strip_into_staged(b, tile, first, pending, keep_pairs, dst);
return;
}
rt::push_bytes(dst, &b[tile as usize..tile_end as usize]);
tile = tile_end;
}
}

/// Cold entry wrapper when `pending` is active on entry.
#[cold]
pub(crate) fn strip_into_pending(b: &[u8], pending: &mut Pending, mode: Strip, dst: &mut Bytes) {
let start: u64 = string_end(b, 0, pending);
if start >= b.len() as u64 {
return;
}
let keep_pairs: bool = matches!(mode, Strip::KeepPairs);
let dn: u64 = dst.len() as u64;
if dn > 0 && dst[dn.wrapping_sub(1) as usize] == 0xC2 {
strip_into_general(b, start, pending, keep_pairs, dst);
return;
}
let rest = &b[start as usize..b.len()];
strip_into(rest, pending, mode, dst);
}

/// Cold single-byte path for `ESC` or non-ASCII bytes when `pending` is `.None`.
#[cold]
pub(crate) fn strip_into_one_slow(c0: u8, dst: &mut Bytes) {
if c0 == 0x1B {
return;
}
if is_c1_trail(c0) {
let dn: u64 = dst.len() as u64;
if dn > 0 && dst[dn.wrapping_sub(1) as usize] == 0xC2 {
dst.truncate(dn.wrapping_sub(1) as usize);
push_fffd(dst);
}
}
rt::push_byte(dst, c0);
}

/// Out-of-line multi-byte dispatcher (`n >= 2`, `pending` is `.None`) keeping `strip_into` tiny.
#[inline(never)]
pub(crate) fn strip_into_multi(b: &[u8], pending: &mut Pending, mode: Strip, dst: &mut Bytes) {
let n: u64 = b.len() as u64;
let dn: u64 = dst.len() as u64;
if dn > 0 && dst[dn.wrapping_sub(1) as usize] == 0xC2 {
strip_into_general(b, 0, pending, matches!(mode, Strip::KeepPairs), dst);
return;
}
if n > 32768 {
strip_into_large(b, pending, matches!(mode, Strip::KeepPairs), dst);
return;
}
let first: u64 = find_control(b, 0, n);
if first == n {
if n <= 32 {
push_tiny(dst, b, n);
} else {
rt::push_bytes(dst, b);
}
return;
}
if n <= 64 {
strip_into_tiny(b, first, pending, matches!(mode, Strip::KeepPairs), dst);
return;
}
if n <= 256 {
strip_into_line(b, first, pending, matches!(mode, Strip::KeepPairs), dst);
return;
}
bytes_reserve(dst, n);
strip_into_staged(b, 0, first, pending, matches!(mode, Strip::KeepPairs), dst);
}

/// Append text outside controls (retaining VT500-executed non-NUL C0 bytes embedded inside
/// ESC, ESC-intermediate, and CSI sequences, while ignoring NUL and DEL and control-string bodies).
/// Carry pending across lines, never across files.
/// When appending to a nonempty `dst`, a trailing stray `0xC2` is replaced with U+FFFD if the
/// next retained byte is in `0x80..=0x9F`, preventing cross-call C1 control synthesis.
#[inline]
pub fn strip_into(b: &[u8], pending: &mut Pending, mode: Strip, dst: &mut Bytes) {
let n: u64 = b.len() as u64;
if n == 0 {
return;
}
if matches!(*pending, Pending::None) {
if n == 1 {
let c0: u8 = b[0];
if c0 != 0x1B && c0 < 0x80 {
rt::push_byte(dst, c0);
} else {
strip_into_one_slow(c0, dst);
}
return;
}
strip_into_multi(b, pending, mode, dst);
return;
}
strip_into_pending(b, pending, mode, dst);
}
