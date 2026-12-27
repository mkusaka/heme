//! `apps/bawk2/fmt.blood`.
use crate::*;

pub const FMT_FLAG_LEFT: u8 = NUM_FLAG_LEFT;

pub const FMT_FLAG_PLUS: u8 = NUM_FLAG_PLUS;

pub const FMT_FLAG_SPACE: u8 = NUM_FLAG_SPACE;

pub const FMT_FLAG_ALT: u8 = NUM_FLAG_HASH;

pub const FMT_FLAG_ZERO: u8 = NUM_FLAG_ZERO;

pub const FMT_CACHE_MAX_DYNAMIC: u64 = 256;

pub const FMT_CACHE_MAX_BYTES: u64 = 8_388_608;

pub const FMT_MAX_WIDTH_OR_PREC: u64 = NUM_MAX_DIM;

pub(crate) const FMT_SPARE_CHUNK: u64 = 65_536;

pub(crate) const FMT_NONE_SLOT: u64 = u64::MAX;

pub(crate) const FMT_PART_EST_BYTES: u64 = 24;

#[derive(Debug)]
pub struct FmtCacheEntry {
pub active: bool,
pub gen_: u32,
pub pins: u32,
pub stamp: u64,
pub plan: FmtPlan,
}

#[derive(Debug)]
pub struct FmtCache {
pub const_count: u64,
pub entries: Vec<FmtCacheEntry>,
pub clock: u64,
}

impl FmtCache {
pub fn new() -> FmtCache {
FmtCache { const_count: 0, entries: Vec::new(), clock: 0 }
}
}

#[inline]
pub(crate) fn next_fmt_gen(gen_: u32) -> u32 {
if gen_ == u32::MAX {
1
} else {
gen_ + 1
}
}

#[inline]
pub(crate) fn plan_byte_cost(plan: &FmtPlan) -> u64 {
plan.raw.len() as u64 + plan.parts.len() as u64 * FMT_PART_EST_BYTES
}

pub(crate) fn empty_fmt_plan() -> FmtPlan {
FmtPlan { raw: Bytes::new(), parts: Vec::new(), arg_count: 0, arg_kinds: Vec::new() }
}

pub(crate) fn find_lru_unpinned(cache: &FmtCache, dyn_start: u64) -> u64 {
let mut best: u64 = FMT_NONE_SLOT;
let mut best_stamp: u64 = u64::MAX;
for i in dyn_start..cache.entries.len() as u64 {
if cache.entries[i as usize].active && cache.entries[i as usize].pins == 0 {
let st: u64 = cache.entries[i as usize].stamp;
if best == FMT_NONE_SLOT || st < best_stamp {
best = i;
best_stamp = st;
}
}
}
best
}

impl FmtCache {
/// Returns `true` when `h` refers to an active entry with a matching generation.
#[inline]
pub fn is_live(&self, h: FmtHandle) -> bool {
if h.gen_ == 0 {
return false;
}
let idx: u64 = h.id as u64;
idx < self.entries.len() as u64 && self.entries[idx as usize].active && self.entries[idx as usize].gen_ == h.gen_
}
}

impl FmtCache {
/// Increments the eviction-protection pin count for a live handle (saturating at `u32.MAX`).
#[inline]
pub fn pin(&mut self, h: FmtHandle) -> bool {
if !self.is_live(h) {
return false;
}
let idx: u64 = h.id as u64;
if self.entries[idx as usize].pins < u32::MAX {
self.entries[idx as usize].pins += 1;
}
true
}
}

impl FmtCache {
/// Decrements a non-saturated pin count for a live handle.
#[inline]
pub fn unpin(&mut self, h: FmtHandle) -> bool {
if !self.is_live(h) {
return false;
}
let idx: u64 = h.id as u64;
if self.entries[idx as usize].pins > 0 && self.entries[idx as usize].pins < u32::MAX {
self.entries[idx as usize].pins -= 1;
}
true
}
}

impl FmtCache {
/// Inserts or retrieves a compiled dynamic format plan under `cache`.
/// Entries `0..cache.const_count` and pinned entries (`pins > 0`) are never evicted.
/// Dynamic entries are bounded by `FMT_CACHE_MAX_DYNAMIC` slots and `FMT_CACHE_MAX_BYTES`.
pub fn get_or_compile(&mut self, raw_fmt: &[u8]) -> Result<FmtHandle, RuntimeError> {
self.clock = self.clock.wrapping_add(1);
let stamp: u64 = self.clock;
let total: u64 = self.entries.len() as u64;
let dyn_start: u64 = if self.const_count <= total {
self.const_count
} else {
total
};
for i in 0..total {
if self.entries[i as usize].active && rt::bytes::eq(&self.entries[i as usize].plan.raw, raw_fmt) {
if i >= dyn_start {
self.entries[i as usize].stamp = stamp;
}
return Ok(FmtHandle { id: i as u32, gen_: self.entries[i as usize].gen_ });
}
}
// Compile before evicting so invalid format strings never disturb cached entries.
let plan: FmtPlan = fmt_compile(raw_fmt)?;
let new_bytes: u64 = plan_byte_cost(&plan);
let mut used_bytes: u64 = 0;
let mut pinned_bytes: u64 = 0;
for i in dyn_start..total {
if self.entries[i as usize].active {
let cost: u64 = plan_byte_cost(&self.entries[i as usize].plan);
used_bytes += cost;
if self.entries[i as usize].pins > 0 {
pinned_bytes += cost;
}
}
}
if new_bytes > FMT_CACHE_MAX_BYTES || pinned_bytes > FMT_CACHE_MAX_BYTES - new_bytes {
return Err(RuntimeError { msg: Str::lit("printf format cache budget exceeded"), safe: false });
}
while used_bytes > FMT_CACHE_MAX_BYTES - new_bytes {
let victim: u64 = find_lru_unpinned(self, dyn_start);
if victim == FMT_NONE_SLOT {
return Err(RuntimeError { msg: Str::lit("printf format cache budget exceeded"), safe: false });
}
used_bytes -= plan_byte_cost(&self.entries[victim as usize].plan);
let ng: u32 = next_fmt_gen(self.entries[victim as usize].gen_);
self.entries[victim as usize].active = false;
self.entries[victim as usize].gen_ = ng;
let _ = std::mem::replace(&mut self.entries[victim as usize].plan, empty_fmt_plan());
}
for i in dyn_start..total {
if !self.entries[i as usize].active && self.entries[i as usize].pins == 0 {
let gen_: u32 = if self.entries[i as usize].gen_ == 0 {
1
} else {
self.entries[i as usize].gen_
};
self.entries[i as usize].active = true;
self.entries[i as usize].gen_ = gen_;
self.entries[i as usize].stamp = stamp;
let _ = std::mem::replace(&mut self.entries[i as usize].plan, plan);
return Ok(FmtHandle { id: i as u32, gen_ });
}
}
if total - dyn_start < FMT_CACHE_MAX_DYNAMIC {
let id: u32 = total as u32;
self.entries.push(FmtCacheEntry { active: true, gen_: 1, pins: 0, stamp, plan });
return Ok(FmtHandle { id, gen_: 1 });
}
let victim: u64 = find_lru_unpinned(self, dyn_start);
if victim == FMT_NONE_SLOT {
return Err(RuntimeError { msg: Str::lit("printf format cache exhausted"), safe: false });
}
let ng: u32 = next_fmt_gen(self.entries[victim as usize].gen_);
self.entries[victim as usize].active = true;
self.entries[victim as usize].gen_ = ng;
self.entries[victim as usize].pins = 0;
self.entries[victim as usize].stamp = stamp;
let _ = std::mem::replace(&mut self.entries[victim as usize].plan, plan);
Ok(FmtHandle { id: victim as u32, gen_: ng })
}
}

#[inline]
pub(crate) fn bump_arg_count(arg_count: &mut u32) -> Result<(), RuntimeError> {
if *arg_count >= u32::MAX {
return Err(RuntimeError { msg: Str::lit("printf format has too many arguments"), safe: false });
}
*arg_count += 1;
Ok(())
}

pub(crate) fn reject_dollar(raw: &[u8], i: u64) -> Result<(), RuntimeError> {
if i < raw.len() as u64 && raw[i as usize] == b'$' {
return Err(RuntimeError { msg: Str::lit("'$' not permitted in awk formats"), safe: false });
};
Ok(())
}

pub(crate) fn parse_dim_digits(raw: &[u8], i: &mut u64, ignore_val: bool) -> Result<u32, RuntimeError> {
let mut v: u64 = 0;
while *i < raw.len() as u64 && raw[*i as usize] >= b'0' && raw[*i as usize] <= b'9' {
if !ignore_val {
v = v * 10 + (raw[*i as usize] - b'0') as u64;
if v > FMT_MAX_WIDTH_OR_PREC {
return Err(RuntimeError { msg: Str::lit("printf width or precision exceeds 1000000"), safe: false });
}
}
*i += 1;
}
reject_dollar(raw, *i)?;
Ok(v as u32)
}

/// Compiles a POSIX `printf`/`sprintf` format string into a `FmtPlan`.
/// Supports flags (`-`, `+`, ` `, `#`, `0`, no-op `'`), width/precision (incl. `*`, capped at
/// `FMT_MAX_WIDTH_OR_PREC`), C99 length modifiers (`h`, `hh`, `l`, `ll`, `j`, `z`, `t`, `L`),
/// and all POSIX conversions (`c d i u o x X f F e E g G a A s %`).
pub fn fmt_compile(raw_fmt: &[u8]) -> Result<FmtPlan, RuntimeError> {
let n: u64 = raw_fmt.len() as u64;
if n > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
let mut raw: Bytes = Bytes::with_capacity(n as usize);
rt::push_bytes(&mut raw, raw_fmt);
let mut parts: Vec<FmtPart> = Vec::new();
let mut arg_kinds: Vec<u8> = Vec::new();
let mut arg_count: u32 = 0;
let mut i: u64 = 0;
while i < n {
let pct: u64 = rt::bytes::find_byte(raw_fmt, i, n, b'%');
if pct > i {
parts.push(FmtPart::Lit { off: i as u32, len: (pct - i) as u32 });
}
if pct >= n {
break;
}
i = pct + 1;
if i >= n {
return Err(RuntimeError { msg: Str::lit("incomplete printf format specifier"), safe: false });
}
if raw_fmt[i as usize] == b'%' {
parts.push(FmtPart::Spec(FmtSpec { conv: FmtConv::Pct, flags: 0, width: FmtDim::None, prec: FmtDim::None }));
i += 1;
continue;
}
let mut flags: u8 = 0;
while i < n {
let fb: u8 = raw_fmt[i as usize];
if fb == b'-' {
flags = flags | FMT_FLAG_LEFT;
} else if fb == b'+' {
flags = flags | FMT_FLAG_PLUS;
} else if fb == b' ' {
flags = flags | FMT_FLAG_SPACE;
} else if fb == b'#' {
flags = flags | FMT_FLAG_ALT;
} else if fb == b'0' {
flags = flags | FMT_FLAG_ZERO;
} else if fb != b'\'' {
break;
}
i += 1;
}
let mut width: FmtDim = FmtDim::None;
if i < n && raw_fmt[i as usize] == b'*' {
i += 1;
reject_dollar(raw_fmt, i)?;
bump_arg_count(&mut arg_count)?;
arg_kinds.push(0);
width = FmtDim::Star;
} else if i < n && raw_fmt[i as usize] >= b'0' && raw_fmt[i as usize] <= b'9' {
width = FmtDim::Lit(parse_dim_digits(raw_fmt, &mut i, false)?);
}
let mut prec: FmtDim = FmtDim::None;
if i < n && raw_fmt[i as usize] == b'.' {
i += 1;
if i < n && raw_fmt[i as usize] == b'*' {
i += 1;
reject_dollar(raw_fmt, i)?;
bump_arg_count(&mut arg_count)?;
arg_kinds.push(0);
prec = FmtDim::Star;
} else {
let neg_prec: bool = i < n && raw_fmt[i as usize] == b'-';
if neg_prec {
i += 1;
}
let pv: u32 = parse_dim_digits(raw_fmt, &mut i, neg_prec)?;
if !neg_prec {
prec = FmtDim::Lit(pv);
}
}
}
let mut had_len_mod: bool = false;
if i < n {
let lb: u8 = raw_fmt[i as usize];
if lb == b'h' || lb == b'l' {
had_len_mod = true;
i += 1;
if i < n && raw_fmt[i as usize] == lb {
i += 1;
}
} else if lb == b'j' || lb == b'z' || lb == b't' || lb == b'L' {
had_len_mod = true;
i += 1;
}
}
if i >= n {
if had_len_mod {
return Err(RuntimeError { msg: Str::lit("weird printf conversion"), safe: false });
}
return Err(RuntimeError { msg: Str::lit("incomplete printf format specifier"), safe: false });
}
let c: u8 = raw_fmt[i as usize];
i += 1;
if c == b'%' {
parts.push(FmtPart::Spec(FmtSpec { conv: FmtConv::Pct, flags: 0, width, prec }));
continue;
}
let conv: FmtConv = match parse_conv_byte(c) {
Some(v) => v,
None => return Err(RuntimeError { msg: Str::lit("weird printf conversion"), safe: false }),
};
bump_arg_count(&mut arg_count)?;
let ak: u8 = if matches!(conv, FmtConv::Str) {
1
} else if matches!(conv, FmtConv::Chr) {
2
} else {
0
};
arg_kinds.push(ak);
parts.push(FmtPart::Spec(FmtSpec { conv, flags, width, prec }));
}
Ok(FmtPlan { raw, parts, arg_count, arg_kinds })
}

#[inline(always)]
pub(crate) fn check_out_budget(cur: u64, add: u64) -> Result<(), RuntimeError> {
if add > MAX_STR_BYTES || cur > MAX_STR_BYTES.wrapping_sub(add) {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
};
Ok(())
}

/// Appends `count` copies of `ch` using bounded `SpareWriter.fill` chunks (never traps).
pub(crate) fn push_repeated(out: &mut Bytes, ch: u8, count: u64) {
if count == 0 {
return;
}
bytes_reserve(out, count);
let mut rem: u64 = count;
while rem > 0 {
let chunk: u64 = if rem > FMT_SPARE_CHUNK {
FMT_SPARE_CHUNK
} else {
rem
};
let _ = write_spare(out, chunk, |w: &mut SpareWriter| w.fill(ch, chunk));
rem -= chunk;
}
}

#[inline]
pub(crate) fn i64_sign_mag(v: i64) -> (bool, u64) {
if v == i64::MIN {
(true, 9223372036854775808)
} else if v < 0 {
(true, 0i64.wrapping_sub(v) as u64)
} else {
(false, v as u64)
}
}

#[inline]
pub(crate) fn sign_byte(neg: bool, flags: u8) -> u8 {
if neg {
b'-'
} else if (flags & FMT_FLAG_PLUS) != 0 {
b'+'
} else if (flags & FMT_FLAG_SPACE) != 0 {
b' '
} else {
0
}
}

#[inline(always)]
pub(crate) fn arg_to_f64(a: FmtArg, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8]) -> f64 {
match a {
FmtArg::Int(val) => val as f64,
FmtArg::Float(val) => val,
FmtArg::StrId(id) => parse_prefix_f64(if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
}),
FmtArg::RecSpan { lo, hi } => parse_prefix_f64(&rec0[lo as usize..hi as usize]),
FmtArg::Uninit => 0.0,
}
}

#[inline]
pub(crate) fn arg_to_u64(a: FmtArg, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8]) -> u64 {
match a {
FmtArg::Int(val) => val as u64,
FmtArg::Uninit => 0,
FmtArg::Float(..) | FmtArg::StrId(..) | FmtArg::RecSpan { .. } => num_f64_to_u64_wrap(arg_to_f64(a, pool, consts, spans, rec0)),
}
}

/// Returns `true` iff `s` is a canonical base-10 integer of at most 15 digits (`< 2^53`),
/// matching `^(0|[1-9][0-9]*)$` (or also `^-[1-9][0-9]*$` when `allow_neg` is `true`).
/// Rejects `"-0"`, leading zeros, signs `'+'`, and whitespace so `printf` matches `f64` exactly.
#[inline]
pub(crate) fn is_canon_int_slice(s: &[u8], allow_neg: bool) -> bool {
let n: u64 = s.len() as u64;
if n == 0 {
return false;
}
let mut i: u64 = 0;
if s[0] == b'-' {
if !allow_neg || n < 2 || n > 16 {
return false;
}
i = 1;
if s[1] < b'1' || s[1] > b'9' {
return false;
}
} else {
if n > 15 {
return false;
}
if n == 1 {
return s[0] >= b'0' && s[0] <= b'9';
}
if s[0] < b'1' || s[0] > b'9' {
return false;
}
}
i += 1;
while i < n {
let b: u8 = s[i as usize];
if b < b'0' || b > b'9' {
return false;
}
i += 1;
}
true
}

#[inline]
pub(crate) fn utf_prefix_and_count(bytes: &[u8], has_prec: bool, max_chars: u64, enc: Encoding) -> (u64, u64) {
let take: u64 = if has_prec && max_chars < bytes.len() as u64 {
max_chars
} else {
bytes.len() as u64
};
if take == 0 {
return (0, 0);
}
if matches!(enc, Encoding::Single) || rt::bytes::is_ascii(&bytes[..take as usize]) {
return (take, take);
}
let mut at: u64 = 0;
let mut count: u64 = 0;
while at < bytes.len() as u64 && (!has_prec || count < max_chars) {
at = at.wrapping_add(decode_unit(bytes, at, enc).byte_len);
count = count.wrapping_add(1);
}
(at, count)
}

pub(crate) fn emit_padded_bytes(out: &mut Bytes, piece: &[u8], char_w: u64, flags: u8, width: u64) -> Result<(), RuntimeError> {
let pad: u64 = if width > char_w {
width - char_w
} else {
0
};
check_out_budget(out.len() as u64, piece.len() as u64 + pad)?;
let left: bool = (flags & FMT_FLAG_LEFT) != 0;
if !left && pad > 0 {
push_repeated(out, b' ', pad);
}
rt::push_bytes(out, piece);
if left && pad > 0 {
push_repeated(out, b' ', pad);
};
Ok(())
}

#[inline]
pub(crate) fn emit_str_slice(out: &mut Bytes, src: &[u8], flags: u8, width: u64, has_prec: bool, prec: u64, enc: Encoding) -> Result<(), RuntimeError> {
if width == 0 && !has_prec {
check_out_budget(out.len() as u64, src.len() as u64)?;
rt::push_bytes(out, src);
return Ok(());
}
let (byte_end, char_w) = utf_prefix_and_count(src, has_prec, prec, enc);
emit_padded_bytes(out, &src[..byte_end as usize], char_w, flags, width)
}

pub(crate) fn emit_char_code(out: &mut Bytes, cv: i64, flags: u8, width: u64, enc: Encoding) -> Result<(), RuntimeError> {
let pad: u64 = if width > 1 {
width.wrapping_sub(1)
} else {
0
};
let left: bool = (flags & FMT_FLAG_LEFT) != 0;
let is_scalar: bool = matches!(enc, Encoding::Utf8) && cv >= 0 && cv <= 0x10ffff && !(cv >= 0xd800 && cv <= 0xdfff);
let cbytes: u64 = if !is_scalar || cv < 0x80 {
1
} else if cv < 0x800 {
2
} else if cv < 0x10000 {
3
} else {
4
};
check_out_budget(out.len() as u64, cbytes.wrapping_add(pad))?;
if !left && pad > 0 {
push_repeated(out, b' ', pad);
}
if is_scalar {
let _ = rt::bytes::bytes_::push_scalar(out, cv as u32);
} else {
rt::push_byte(out, (cv as u64 & 0xff) as u8);
}
if left && pad > 0 {
push_repeated(out, b' ', pad);
};
Ok(())
}

/// Writes leading spaces, prefix, and zero-padding for a formatted integer; returns `(left, pad)`.
pub(crate) fn emit_num_head(out: &mut Bytes, p0: u8, p1: u8, plen: u64, prec_zeros: u64, raw_len: u64, flags: u8, width: u64, has_prec: bool) -> Result<(bool, u64), RuntimeError> {
let total: u64 = plen + prec_zeros + raw_len;
let pad: u64 = if width > total {
width - total
} else {
0
};
check_out_budget(out.len() as u64, total + pad)?;
let left: bool = (flags & FMT_FLAG_LEFT) != 0;
let zero_pad: bool = !left && !has_prec && (flags & FMT_FLAG_ZERO) != 0;
bytes_reserve(out, total + pad);
if !left && pad > 0 && !zero_pad {
push_repeated(out, b' ', pad);
}
if plen >= 1 {
rt::push_byte(out, p0);
}
if plen >= 2 {
rt::push_byte(out, p1);
}
if zero_pad && pad > 0 {
push_repeated(out, b'0', pad);
}
if prec_zeros > 0 {
push_repeated(out, b'0', prec_zeros);
}
Ok((left, pad))
}

/// Shared decimal integer emitter used identically by `%d`, `%1d`, `%08d`, and `%u`.
pub(crate) fn emit_dec_u64(out: &mut Bytes, sign: u8, mag: u64, flags: u8, width: u64, has_prec: bool, prec: u64) -> Result<(), RuntimeError> {
let raw_len: u64 = if has_prec && prec == 0 && mag == 0 {
0
} else {
rt::text::decimal_len(mag)
};
let pz: u64 = if has_prec && prec > raw_len {
prec - raw_len
} else {
0
};
let (left, pad) = emit_num_head(out, sign, 0, if sign != 0 {
1
} else {
0
}, pz, raw_len, flags, width, has_prec)?;
if raw_len > 0 {
fmt_u64_into(out, mag);
}
if left && pad > 0 {
push_repeated(out, b' ', pad);
};
Ok(())
}

#[inline]
pub(crate) fn emit_radix_u64(out: &mut Bytes, uv: u64, conv: FmtConv, flags: u8, width: u64, has_prec: bool, prec: u64) -> Result<(), RuntimeError> {
let mut buf: [u8; 24] = [0u8; 24];
let mut start: u64 = 24;
if !(has_prec && prec == 0 && uv == 0) {
let mut v: u64 = uv;
let is_oct: bool = matches!(conv, FmtConv::Oct);
let upper: bool = matches!(conv, FmtConv::HexHi);
let shift: u64 = if is_oct {
3
} else {
4
};
let mask: u64 = if is_oct {
7
} else {
15
};
loop {
start = start.wrapping_sub(1);
let d: u8 = (v & mask) as u8;
buf[start as usize] = if d < 10 {
b'0'.wrapping_add(d)
} else if upper {
b'A'.wrapping_add(d.wrapping_sub(10))
} else {
b'a'.wrapping_add(d.wrapping_sub(10))
};
v = v.wrapping_shr(shift as u32);
if v == 0 {
break;
}
}
}
let raw_len: u64 = 24u64.wrapping_sub(start);
let mut pz: u64 = if has_prec && prec > raw_len {
prec.wrapping_sub(raw_len)
} else {
0
};
let mut p0: u8 = 0;
let mut p1: u8 = 0;
let mut plen: u64 = 0;
if (flags & FMT_FLAG_ALT) != 0 {
if matches!(conv, FmtConv::Oct) {
if raw_len == 0 || (uv != 0 && pz == 0) {
pz = pz.wrapping_add(1);
}
} else if uv != 0 {
p0 = b'0';
p1 = if matches!(conv, FmtConv::HexHi) {
b'X'
} else {
b'x'
};
plen = 2;
}
}
let (left, pad) = emit_num_head(out, p0, p1, plen, pz, raw_len, flags, width, has_prec)?;
if raw_len > 0 {
rt::push_bytes(out, &buf[start as usize..24]);
}
if left && pad > 0 {
push_repeated(out, b' ', pad);
};
Ok(())
}

/// Resolves a dynamic `*` dimension, returning `(is_neg, mag)` and checking `FMT_MAX_WIDTH_OR_PREC`
/// before converting floats to `i64` (so `+1e19` never wraps negative).
pub(crate) fn resolve_star_dim(a: FmtArg, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8], allow_any_neg: bool) -> Result<(bool, u64), RuntimeError> {
let limit_f: f64 = FMT_MAX_WIDTH_OR_PREC as f64;
let (neg, mag) = match a {
FmtArg::Int(val) => i64_sign_mag(val),
FmtArg::Uninit => (false, 0),
FmtArg::Float(..) | FmtArg::StrId(..) | FmtArg::RecSpan { .. } => {
let fv: f64 = arg_to_f64(a, pool, consts, spans, rec0);
if fv.is_nan() {
(false, 0)
} else {
let t: f64 = fv.trunc();
if t > limit_f {
return Err(RuntimeError { msg: Str::lit("printf width or precision exceeds 1000000"), safe: false });
}
if t < 0.0 - limit_f {
if allow_any_neg {
return Ok((true, 0));
}
return Err(RuntimeError { msg: Str::lit("printf width or precision exceeds 1000000"), safe: false });
}
i64_sign_mag(t as i64)
}
},
};
if neg && allow_any_neg {
return Ok((true, 0));
}
if mag > FMT_MAX_WIDTH_OR_PREC {
return Err(RuntimeError { msg: Str::lit("printf width or precision exceeds 1000000"), safe: false });
}
Ok((neg, mag))
}

#[inline]
pub(crate) fn emit_dec_f64(out: &mut Bytes, scratch: &mut Bytes, fv: f64, flags: u8, width: u64, has_prec: bool, prec: u64, enc: Encoding) -> Result<(), RuntimeError> {
let tf: f64 = if fv.is_finite() {
fv.trunc()
} else {
0.0
};
if tf >= 18446744073709551616.0 || tf < -9223372036854775808.0 {
let neg: bool = tf < 0.0;
scratch.clear();
format_float_spec_into(scratch, if neg {
0.0 - tf
} else {
tf
}, FmtConv::FixLo, 0, 0, 0, enc);
let digits = &*scratch;
let sign: u8 = sign_byte(neg, flags);
let pz: u64 = if has_prec && prec > digits.len() as u64 {
prec - digits.len() as u64
} else {
0
};
let (left, pad) = emit_num_head(out, sign, 0, if sign != 0 {
1
} else {
0
}, pz, digits.len() as u64, flags, width, has_prec)?;
rt::push_bytes(out, digits);
if left && pad > 0 {
push_repeated(out, b' ', pad);
};
Ok(())
} else if tf >= 9223372036854775808.0 {
emit_dec_u64(out, sign_byte(false, flags), tf as u64, flags, width, has_prec, prec)
} else {
let (neg, mag) = i64_sign_mag(tf as i64);
emit_dec_u64(out, sign_byte(neg, flags), mag, flags, width, has_prec, prec)
}
}

pub(crate) fn emit_chr_arg(out: &mut Bytes, a: FmtArg, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8], flags: u8, width: u64, enc: Encoding) -> Result<(), RuntimeError> {
match a {
FmtArg::StrId(id) => {
let sb = if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
};
if sb.is_empty() {
let nul: [u8; 1] = [0];
emit_padded_bytes(out, &nul, 1, flags, width)
} else {
emit_padded_bytes(out, &sb[..decode_unit(sb, 0, enc).byte_len as usize], 1, flags, width)
}
},
FmtArg::RecSpan { lo, hi } => {
let sb = &rec0[lo as usize..hi as usize];
if sb.is_empty() {
let nul: [u8; 1] = [0];
emit_padded_bytes(out, &nul, 1, flags, width)
} else {
emit_padded_bytes(out, &sb[..decode_unit(sb, 0, enc).byte_len as usize], 1, flags, width)
}
},
FmtArg::Uninit => emit_char_code(out, 0, flags, width, enc),
FmtArg::Int(val) => emit_char_code(out, val, flags, width, enc),
FmtArg::Float(val) => emit_char_code(out, num_f64_to_i64_wrap(val), flags, width, enc),
}
}

#[inline(always)]
pub(crate) fn emit_float_arg(out: &mut Bytes, a: FmtArg, conv: FmtConv, pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8], flags: u8, width: u64, has_prec: bool, prec: u64, enc: Encoding) -> Result<(), RuntimeError> {
let ep: u64 = if has_prec {
prec
} else {
6
};
if (matches!(conv, FmtConv::FixLo) || matches!(conv, FmtConv::FixHi)) && ep >= 1 && ep <= 14 && (flags & (FMT_FLAG_PLUS | FMT_FLAG_SPACE)) == 0 && (width == 0 || (flags & FMT_FLAG_ZERO) == 0 || (flags & FMT_FLAG_LEFT) != 0) {
let sb = match a {
FmtArg::RecSpan { lo, hi } => &rec0[lo as usize..hi as usize],
FmtArg::StrId(id) => if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
},
_ => &rec0[..0],
};
if sb.len() as u64 > ep + 1 && sb.len() <= 16 && sb[(sb.len() as u64 - ep - 1) as usize] == b'.' && is_canon_int_slice(&sb[..(sb.len() as u64 - ep - 1) as usize], false) {
let mut ok: bool = true;
let mut i: u64 = sb.len() as u64 - ep;
while i < sb.len() as u64 {
if sb[i as usize] < b'0' || sb[i as usize] > b'9' {
ok = false;
break;
}
i += 1;
}
if ok {
emit_bytes_or_padded(out, sb, flags, width)?;
return Ok(());
}
}
}
let fv: f64 = arg_to_f64(a, pool, consts, spans, rec0);
let eff_flags: u8 = if (flags & FMT_FLAG_LEFT) != 0 {
flags & (0xff ^ FMT_FLAG_ZERO)
} else {
flags
};
let eff_prec: i32 = if has_prec {
prec as i32
} else {
-1
};
check_out_budget(out.len() as u64, width + (if has_prec {
prec
} else {
0
}))?;
format_float_spec_into(out, fv, conv, eff_flags, width as i32, eff_prec, enc);
if out.len() as u64 > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
};
Ok(())
}

#[inline]
pub(crate) fn emit_bytes_or_padded(out: &mut Bytes, sb: &[u8], flags: u8, width: u64) -> Result<(), RuntimeError> {
if width <= sb.len() as u64 {
check_out_budget(out.len() as u64, sb.len() as u64)?;
if sb.len() == 1 {
rt::push_byte(out, sb[0]);
} else if !sb.is_empty() {
rt::push_bytes(out, sb);
};
Ok(())
} else {
emit_padded_bytes(out, sb, sb.len() as u64, flags, width)
}
}

pub(crate) fn fmt_render_inner(out: &mut Bytes, scratch: &mut Bytes, plan: &FmtPlan, args: &[FmtArg], pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8], convfmt: &[u8], enc: Encoding) -> Result<(), RuntimeError> {
let mut arg_idx: u64 = 0;
let raw = &plan.raw[..];
for i in 0..plan.parts.len() as u64 {
match plan.parts[i as usize] {
FmtPart::Lit { off, len } => {
let lo: u64 = off as u64;
let seg_len: u64 = len as u64;
if seg_len == 1 {
if out.len() as u64 >= MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
rt::push_byte(out, raw[lo as usize]);
} else {
check_out_budget(out.len() as u64, seg_len)?;
rt::push_bytes(out, &raw[lo as usize..(lo + seg_len) as usize]);
}
},
FmtPart::Spec(spec) => {
let mut flags: u8 = spec.flags;
let width: u64 = match spec.width {
FmtDim::None => 0,
FmtDim::Lit(n) => n as u64,
FmtDim::Star => {
let (neg, w) = resolve_star_dim(args[arg_idx as usize], pool, consts, spans, rec0, false)?;
arg_idx += 1;
if neg {
flags = flags | FMT_FLAG_LEFT;
}
w
},
};
let (has_prec, prec) = match spec.prec {
FmtDim::None => (false, 0u64),
FmtDim::Lit(n) => (true, n as u64),
FmtDim::Star => {
let (neg, p) = resolve_star_dim(args[arg_idx as usize], pool, consts, spans, rec0, true)?;
arg_idx += 1;
if neg {
(false, 0)
} else {
(true, p)
}
},
};
if matches!(spec.conv, FmtConv::Pct) {
if out.len() as u64 >= MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
rt::push_byte(out, b'%');
continue;
}
let a: FmtArg = args[arg_idx as usize];
arg_idx += 1;
match spec.conv {
FmtConv::Str => match a {
FmtArg::RecSpan { lo, hi } => emit_str_slice(out, &rec0[lo as usize..hi as usize], flags, width, has_prec, prec, enc)?,
FmtArg::StrId(id) => emit_str_slice(out, if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
}, flags, width, has_prec, prec, enc)?,
FmtArg::Uninit => emit_str_slice(out, b"", flags, width, has_prec, prec, enc)?,
FmtArg::Int(val) => if width == 0 && !has_prec {
let (neg, mag) = i64_sign_mag(val);
check_out_budget(out.len() as u64, rt::text::decimal_len(mag) + (if neg {
1
} else {
0
}))?;
fmt_i64_into(out, val);
} else {
scratch.clear();
fmt_i64_into(scratch, val);
emit_str_slice(out, scratch, flags, width, has_prec, prec, enc)?;
},
FmtArg::Float(val) => if width == 0 && !has_prec {
format_awk_num_into(out, val, convfmt, enc);
if out.len() as u64 > MAX_STR_BYTES {
return Err(RuntimeError { msg: Str::lit("string length limit exceeded"), safe: false });
}
} else {
scratch.clear();
format_awk_num_into(scratch, val, convfmt, enc);
emit_str_slice(out, scratch, flags, width, has_prec, prec, enc)?;
},
},
FmtConv::Dec => match a {
FmtArg::RecSpan { lo, hi } => {
let sb = &rec0[lo as usize..hi as usize];
let plain_pad: bool = !has_prec && (flags & (FMT_FLAG_PLUS | FMT_FLAG_SPACE)) == 0 && (width == 0 || (flags & FMT_FLAG_ZERO) == 0 || (flags & FMT_FLAG_LEFT) != 0);
if plain_pad && is_canon_int_slice(sb, true) {
emit_bytes_or_padded(out, sb, flags, width)?;
} else {
emit_dec_f64(out, scratch, parse_prefix_f64(sb), flags, width, has_prec, prec, enc)?;
}
},
FmtArg::StrId(id) => {
let sb = if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
};
let plain_pad: bool = !has_prec && (flags & (FMT_FLAG_PLUS | FMT_FLAG_SPACE)) == 0 && (width == 0 || (flags & FMT_FLAG_ZERO) == 0 || (flags & FMT_FLAG_LEFT) != 0);
if plain_pad && is_canon_int_slice(sb, true) {
emit_bytes_or_padded(out, sb, flags, width)?;
} else {
emit_dec_f64(out, scratch, parse_prefix_f64(sb), flags, width, has_prec, prec, enc)?;
}
},
FmtArg::Int(val) => {
let (neg, mag) = i64_sign_mag(val);
emit_dec_u64(out, sign_byte(neg, flags), mag, flags, width, has_prec, prec)?;
},
FmtArg::Uninit => emit_dec_u64(out, sign_byte(false, flags), 0, flags, width, has_prec, prec)?,
FmtArg::Float(val) => emit_dec_f64(out, scratch, val, flags, width, has_prec, prec, enc)?,
},
FmtConv::Uint => match a {
FmtArg::RecSpan { lo, hi } => {
let sb = &rec0[lo as usize..hi as usize];
let plain_pad: bool = !has_prec && (width == 0 || (flags & FMT_FLAG_ZERO) == 0 || (flags & FMT_FLAG_LEFT) != 0);
if plain_pad && is_canon_int_slice(sb, false) {
emit_bytes_or_padded(out, sb, flags, width)?;
} else {
emit_dec_u64(out, 0, num_f64_to_u64_wrap(parse_prefix_f64(sb)), flags, width, has_prec, prec)?;
}
},
FmtArg::StrId(id) => {
let sb = if id.is_const() {
const_str_slice(consts, spans, id)
} else {
pool.dyn_slice(id)
};
let plain_pad: bool = !has_prec && (width == 0 || (flags & FMT_FLAG_ZERO) == 0 || (flags & FMT_FLAG_LEFT) != 0);
if plain_pad && is_canon_int_slice(sb, false) {
emit_bytes_or_padded(out, sb, flags, width)?;
} else {
emit_dec_u64(out, 0, num_f64_to_u64_wrap(parse_prefix_f64(sb)), flags, width, has_prec, prec)?;
}
},
_ => emit_dec_u64(out, 0, arg_to_u64(a, pool, consts, spans, rec0), flags, width, has_prec, prec)?,
},
FmtConv::Chr => emit_chr_arg(out, a, pool, consts, spans, rec0, flags, width, enc)?,
FmtConv::Oct | FmtConv::HexLo | FmtConv::HexHi => emit_radix_u64(out, arg_to_u64(a, pool, consts, spans, rec0), spec.conv, flags, width, has_prec, prec)?,
FmtConv::FixLo | FmtConv::FixHi | FmtConv::ExpLo | FmtConv::ExpHi | FmtConv::GenLo | FmtConv::GenHi | FmtConv::HexFloatLo | FmtConv::HexFloatHi => {
emit_float_arg(out, a, spec.conv, pool, consts, spans, rec0, flags, width, has_prec, prec, enc)?;
},
FmtConv::Pct => {},
}
},
}
}
Ok(())
}

/// Renders `plan` with `args` into `out`, borrowing `rec0` for `FmtArg.RecSpan` and reusing
/// `scratch` for intermediate formatting. Rolls back `out` on error.
pub fn fmt_render_with_rec(out: &mut Bytes, scratch: &mut Bytes, plan: &FmtPlan, args: &[FmtArg], pool: &StrPool, consts: &[u8], spans: &[ByteSpan], rec0: &[u8], convfmt: &[u8], enc: Encoding) -> Result<(), RuntimeError> {
if (args.len() as u64) < plan.arg_count as u64 {
return Err(RuntimeError { msg: Str::lit("not enough arguments to satisfy format string"), safe: false });
}
let orig_len: u64 = out.len() as u64;
match fmt_render_inner(out, scratch, plan, args, pool, consts, spans, rec0, convfmt, enc) { Ok(()) => {}, Err(RuntimeError { msg, safe }) => {
out.truncate(orig_len as usize);
return Err(RuntimeError { msg, safe });
}, };
Ok(())
}
