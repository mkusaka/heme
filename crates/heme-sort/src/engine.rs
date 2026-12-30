//! `apps/bsort/engine.blood`.
use crate::*;

/// Hard ceiling on worker lanes (matches `std.tasks.par_for_chunks_mut`'s 64-worker cap).
pub(crate) const ENG_MAX_WORKERS: u64 = 64;

/// Streaming checker read size (1 MiB, L2-resident to cut read syscalls on stdin/streaming).
pub(crate) const ENG_READ_CHUNK: u64 = 1_048_576;

/// Smallest regular file mapped read-only by `-c` / `-C` (keeps `/proc` 0-byte and tiny files on
/// the streaming path).
pub(crate) const ENG_CHECK_MMAP_MIN: u64 = 65_536;

/// Returns the number of workers this run may use: `--parallel 1` forces one, `0` uses
/// the live task pool width, and an explicit request is clamped to the pool width and
/// `ENG_MAX_WORKERS`.
pub(crate) fn eng_effective_workers(opts: &Options) -> u64 {
if opts.parallel == 1 {
return 1;
}
let cap = rdx_min(rt::tasks::width().max(1), ENG_MAX_WORKERS);
if opts.parallel > 0 {
rdx_min(opts.parallel, cap)
} else {
cap
}
}

/// Returns the worker count for sorting a `data_len`-byte buffer, skipping
/// `Tasks.width()` when `rdx_sort_bounded` would clamp the run to one lane.
pub(crate) fn eng_sort_workers(opts: &Options, data_len: u64) -> u64 {
if data_len < RDX_PAR_LANE_BYTES * 2 {
return 1;
}
rdx_min(eng_effective_workers(opts), data_len / RDX_PAR_LANE_BYTES)
}

/// Gather from random input locations in parallel. Each tile has a hard
/// byte cap, not a row cap: a long record cannot make a wave grow to the
/// size of the input. Write completed tiles in rank order on the caller.
pub(crate) const EMIT_TILE: u64 = 524_288;

/// Trailing scratch slack appended to `GatherSlot.buf` so branchless 32-byte wild copies
/// for short and medium records never overrun the tile buffer (excluded from `slot.written`).
pub(crate) const ENG_GATHER_SLOP: u64 = 128;

/// Pre-sized reusable output gather buffer (allocated lazily via `Bytes.zeroed`).
#[derive(Debug)]
pub(crate) struct GatherSlot {
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) written: u64,
pub(crate) buf: Bytes,
}

/// Cold non-overlapping fallback for `eng_copy_bytes` handling tiny (< 8 B) and long (> 64 B)
/// records. Returns without copying on empty or out-of-range bounds.
#[cold]
pub(crate) fn eng_copy_bytes_slow(dst: &mut [u8], pos: u64, src: &[u8], off: u64, n: u64) {
if n == 0 || pos > dst.len() as u64 || n > dst.len() as u64 - pos || off > src.len() as u64 || n > src.len() as u64 - off {
return;
}
let _ = copy_into(&mut dst[pos as usize..(pos + n) as usize], &src[off as usize..(off + n) as usize]);
}

/// Always-inline non-overlapping copy of `n > 0` bytes for typical records (8..64 B),
/// keeping `eng_gather_slot` and `eng_gather_rev_into` call-free with minimal register spills.
#[inline(always)]
pub(crate) fn eng_copy_bytes(dst: &mut [u8], pos: u64, src: &[u8], off: u64, n: u64) {
if n >= 32 && n <= 64 {
let a: U8x32 = U8x32::load(src, off as usize);
let b: U8x32 = U8x32::load(src, off.wrapping_add(n).wrapping_sub(32) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(n).wrapping_sub(32) as usize);
} else if n >= 16 && n < 32 {
let a: U8x16 = U8x16::load(src, off as usize);
let b: U8x16 = U8x16::load(src, off.wrapping_add(n).wrapping_sub(16) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(n).wrapping_sub(16) as usize);
} else if n >= 8 && n < 16 {
let a: u64 = load_u64_le(src, off);
let b: u64 = load_u64_le(src, off.wrapping_add(n).wrapping_sub(8));
store_u64_le(dst, pos, a);
store_u64_le(dst, pos.wrapping_add(n).wrapping_sub(8), b);
} else {
eng_copy_bytes_slow(dst, pos, src, off, n);
}
}

/// Call-free inner gather loop for terminated records up to 128 bytes (including delimiter).
/// Never passes `mut dst` to a callee, keeping `dst`'s pointer and length in registers with
/// zero stack reloads per row. Returns `(next_index, next_pos)` at the first record that is
/// longer than 128 bytes or too close to `data`/`dst` end.
pub(crate) fn eng_gather_fast(data: &[u8], rows: &[LineRec], dst: &mut [u8], start_i: u64, start_pos: u64) -> (u64, u64) {
let row_n: u64 = rows.len() as u64;
let data_n: u64 = data.len() as u64;
let dst_n: u64 = dst.len() as u64;
if start_i >= row_n || start_pos > dst_n || data_n < 32 || dst_n < 32 {
return (start_i, start_pos);
}
let data_s32: u64 = data_n.wrapping_sub(32);
let dst_s32: u64 = dst_n.wrapping_sub(32);
let mut i: u64 = start_i;
let mut pos: u64 = start_pos;
while i < row_n {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
let off: u64 = r.off as u64;
let total: u64 = len.wrapping_add(1);
if len < 31 {
if off > data_s32 || pos > dst_s32 {
break;
}
let a: U8x32 = U8x32::load(data, off as usize);
a.store(dst, pos as usize);
pos = pos.wrapping_add(total);
i = i.wrapping_add(1);
} else if len <= 63 {
if data_n < 64 || dst_n < 64 || off > data_n.wrapping_sub(64) || pos > dst_n.wrapping_sub(64) {
let extra: u64 = len.wrapping_sub(31);
let tail_off: u64 = off.wrapping_add(extra);
let tail_pos: u64 = pos.wrapping_add(extra);
if tail_off > data_s32 || pos > dst_s32 || tail_pos > dst_s32 {
break;
}
let a: U8x32 = U8x32::load(data, off as usize);
let b: U8x32 = U8x32::load(data, tail_off as usize);
a.store(dst, pos as usize);
b.store(dst, tail_pos as usize);
} else {
let extra: u64 = len.wrapping_sub(31);
let a: U8x32 = U8x32::load(data, off as usize);
let b: U8x32 = U8x32::load(data, off.wrapping_add(extra) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(extra) as usize);
}
pos = pos.wrapping_add(total);
i = i.wrapping_add(1);
} else if len <= 127 {
let extra: u64 = len.wrapping_sub(63);
let tail_off: u64 = off.wrapping_add(len.wrapping_sub(31));
let tail_pos: u64 = pos.wrapping_add(len.wrapping_sub(31));
if off > data_s32 || tail_off > data_s32 || pos > dst_s32 || tail_pos > dst_s32 || tail_pos < pos {
break;
}
let w0_: &[_; 64] = rt::window(data, off);
let v0: U8x32 = U8x32::load(w0_, 0);
let v1: U8x32 = U8x32::load(w0_, 32);
let v2: U8x32 = U8x32::load(data, off.wrapping_add(extra) as usize);
let v3: U8x32 = U8x32::load(data, tail_off as usize);
v0.store(dst, pos as usize);
v1.store(dst, pos.wrapping_add(32) as usize);
v2.store(dst, pos.wrapping_add(extra) as usize);
v3.store(dst, tail_pos as usize);
pos = pos.wrapping_add(total);
i = i.wrapping_add(1);
} else if len <= 255 {
let tail: u64 = total.wrapping_sub(128);
let tail_off: u64 = off.wrapping_add(tail);
let tail_pos: u64 = pos.wrapping_add(tail);
if data_n < 128 || dst_n < 128 || off > data_n.wrapping_sub(128) || tail_off > data_n.wrapping_sub(128) || pos > dst_n.wrapping_sub(128) || tail_pos > dst_n.wrapping_sub(128) || tail_pos < pos {
break;
}
let w1_: &[_; 128] = rt::window(data, off);
let v0: U8x32 = U8x32::load(w1_, 0);
let v1: U8x32 = U8x32::load(w1_, 32);
let v2: U8x32 = U8x32::load(w1_, 64);
let v3: U8x32 = U8x32::load(w1_, 96);
let w2_: &[_; 128] = rt::window(data, tail_off);
let t0: U8x32 = U8x32::load(w2_, 0);
let t1: U8x32 = U8x32::load(w2_, 32);
let t2: U8x32 = U8x32::load(w2_, 64);
let t3: U8x32 = U8x32::load(w2_, 96);
v0.store(dst, pos as usize);
v1.store(dst, pos.wrapping_add(32) as usize);
v2.store(dst, pos.wrapping_add(64) as usize);
v3.store(dst, pos.wrapping_add(96) as usize);
t0.store(dst, tail_pos as usize);
t1.store(dst, tail_pos.wrapping_add(32) as usize);
t2.store(dst, tail_pos.wrapping_add(64) as usize);
t3.store(dst, tail_pos.wrapping_add(96) as usize);
pos = pos.wrapping_add(total);
i = i.wrapping_add(1);
} else {
break;
}
}
(i, pos)
}

pub(crate) fn eng_gather_slot(data: &[u8], rows: &[LineRec], delim: u8, slot: &mut GatherSlot) {
let lo: u64 = slot.lo;
let hi: u64 = slot.hi;
if lo >= hi || hi > rows.len() as u64 {
slot.written = 0;
return;
}
let cap: u64 = slot.buf.len() as u64;
let dst = &mut slot.buf[..cap as usize];
let sub = &rows[lo as usize..hi as usize];
let sub_n: u64 = sub.len() as u64;
let data_n: u64 = data.len() as u64;
let mut i: u64 = 0;
let mut pos: u64 = 0;
while i < sub_n {
if sub[i as usize].len <= 255 {
let (ni, np): (u64, u64) = eng_gather_fast(data, sub, dst, i, pos);
i = ni;
pos = np;
if i >= sub_n {
break;
}
}
let r: LineRec = sub[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
if off > data_n || len > data_n.wrapping_sub(off) || pos >= cap || len >= cap.wrapping_sub(pos) {
break;
}
let end: u64 = off.wrapping_add(len);
if end < data_n {
let total: u64 = len.wrapping_add(1);
eng_copy_bytes(dst, pos, data, off, total);
pos = pos.wrapping_add(total);
} else {
if len > 0 {
eng_copy_bytes(dst, pos, data, off, len);
pos = pos.wrapping_add(len);
}
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
i = i.wrapping_add(1);
}
slot.written = pos;
}

/// Call-free reverse gather across 64-byte SIMD blocks for records up to 64 bytes
/// (including delimiter). Stops at the first block containing a record outside the fast
/// path and returns `(blk, remaining_mask, end, pos)` so the caller drains that block safely.
pub(crate) fn eng_gather_rev_fast(data: &[u8], lo: u64, at_in: u64, end_in: u64, delim: u8, dst: &mut [u8], pos_in: u64) -> (u64, u64, u64, u64) {
let data_n: u64 = data.len() as u64;
let dst_n: u64 = dst.len() as u64;
if lo > at_in || at_in > data_n || end_in >= data_n || at_in > end_in || data_n < 64 || dst_n < 32 || pos_in > dst_n {
return (at_in, 0, end_in, pos_in);
}
let data_s32: u64 = data_n.wrapping_sub(32);
let dst_s32: u64 = dst_n.wrapping_sub(32);
let mut at: u64 = at_in;
let mut end: u64 = end_in;
let mut pos: u64 = pos_in;
while at.wrapping_sub(lo) >= 64 {
let blk: u64 = at.wrapping_sub(64);
let w3_: &[_; 64] = rt::window(data, blk);
let v0: U8x32 = U8x32::load(w3_, 0);
let v1: U8x32 = U8x32::load(w3_, 32);
let mut m: u64 = v0.eq(U8x32::splat(delim)).bitmask() as u64 | ((v1.eq(U8x32::splat(delim)).bitmask() as u64) << 32u64);
while m != 0 {
let bit: u64 = 63u64.wrapping_sub(m.leading_zeros() as u64);
let d: u64 = blk.wrapping_add(bit);
let start: u64 = d.wrapping_add(1);
let total: u64 = end.wrapping_sub(start).wrapping_add(1);
if total == 0 || total > 64 {
return (blk, m, end, pos);
}
if dst_n >= 64 && start <= data_n.wrapping_sub(64) && pos <= dst_n.wrapping_sub(64) {
let extra: u64 = if total >= 32 {
total.wrapping_sub(32)
} else {
0
};
let a: U8x32 = U8x32::load(data, start as usize);
let b: U8x32 = U8x32::load(data, start.wrapping_add(extra) as usize);
a.store(dst, pos as usize);
b.store(dst, pos.wrapping_add(extra) as usize);
} else if total < 32 && start <= data_s32 && pos <= dst_s32 {
let a: U8x32 = U8x32::load(data, start as usize);
a.store(dst, pos as usize);
} else {
return (blk, m, end, pos);
}
pos = pos.wrapping_add(total);
end = d;
m ^= 1u64.wrapping_shl(bit as u32);
}
at = blk;
}
(at, 0, end, pos)
}

pub(crate) fn eng_gather_rev_into(data: &[u8], lo: u64, hi: u64, delim: u8, dst: &mut [u8]) -> u64 {
if lo >= hi {
return 0;
}
let mut pos: u64 = 0;
let mut end: u64 = hi.wrapping_sub(1);
if data[end as usize] != delim {
let start = rdx_prev_line_start(data, lo, hi, delim);
let len = hi.wrapping_sub(start);
if len > 0 {
eng_copy_bytes(dst, pos, data, start, len);
pos = pos.wrapping_add(len);
}
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
if start <= lo {
return pos;
}
end = start.wrapping_sub(1);
}
// `end` is the index of the delimiter terminating the record currently waiting to be emitted.
let mut at: u64 = end;
while at.wrapping_sub(lo) >= 64 {
let (nat, rem_m, nend, npos): (u64, u64, u64, u64) = eng_gather_rev_fast(data, lo, at, end, delim, dst, pos);
at = nat;
end = nend;
pos = npos;
if rem_m == 0 {
break;
}
let mut m: u64 = rem_m;
while m != 0 {
let bit: u64 = 63u64.wrapping_sub(m.leading_zeros() as u64);
let d: u64 = at.wrapping_add(bit);
let start: u64 = d.wrapping_add(1);
let total: u64 = end.wrapping_sub(start).wrapping_add(1);
eng_copy_bytes(dst, pos, data, start, total);
pos = pos.wrapping_add(total);
end = d;
m ^= 1u64.wrapping_shl(bit as u32);
}
}
while at > lo {
at = at.wrapping_sub(1);
if data[at as usize] == delim {
let start: u64 = at.wrapping_add(1);
let total: u64 = end.wrapping_sub(start).wrapping_add(1);
eng_copy_bytes(dst, pos, data, start, total);
pos = pos.wrapping_add(total);
end = at;
}
}
let total: u64 = end.wrapping_sub(lo).wrapping_add(1);
eng_copy_bytes(dst, pos, data, lo, total);
pos.wrapping_add(total)
}

/// Single-pass 1T tile gather: fills up to `tile_cap` bytes (or up to `tile_cap + 32` when the
/// fast path copies a trailing `<= 255` B record; `dst` must carry `ENG_GATHER_SLOP` trailing
/// scratch bytes) directly from `rows[start_at..]` without a prior `eng_tile_end` scan.
/// Returns `(next_at, written)`, or `(start_at, 0)` if `rows[start_at]` alone does not fit.
pub(crate) fn eng_gather_fill_1t(data: &[u8], rows: &[LineRec], start_at: u64, delim: u8, tile_cap: u64, dst: &mut [u8]) -> (u64, u64) {
let row_n: u64 = rows.len() as u64;
let data_n: u64 = data.len() as u64;
let dst_n: u64 = dst.len() as u64;
if start_at >= row_n || tile_cap == 0 || tile_cap > dst_n || dst_n.wrapping_sub(tile_cap) < ENG_GATHER_SLOP {
return (start_at, 0);
}
let mut i: u64 = start_at;
let mut pos: u64 = 0;
let safe_lim: u64 = tile_cap.wrapping_add(32);
while i < row_n {
if rows[i as usize].len <= 255 {
let (ni, np): (u64, u64) = eng_gather_fast(data, rows, &mut dst[..safe_lim as usize], i, pos);
i = ni;
pos = np;
if i >= row_n {
break;
}
}
let r: LineRec = rows[i as usize];
let off: u64 = r.off as u64;
let len: u64 = r.len as u64;
if off > data_n || len > data_n.wrapping_sub(off) || pos >= tile_cap || len >= tile_cap.wrapping_sub(pos) {
break;
}
let end: u64 = off.wrapping_add(len);
if end < data_n {
let total: u64 = len.wrapping_add(1);
eng_copy_bytes(dst, pos, data, off, total);
pos = pos.wrapping_add(total);
} else {
if len > 0 {
eng_copy_bytes(dst, pos, data, off, len);
pos = pos.wrapping_add(len);
}
dst[pos as usize] = delim;
pos = pos.wrapping_add(1);
}
i = i.wrapping_add(1);
}
(i, pos)
}

/// Returns the exclusive end index `>= start` of the largest contiguous run of rows
/// whose emitted byte total (`len + 1` each) fits in `tile_cap`.
#[inline(always)]
pub(crate) fn eng_tile_end(rows: &[LineRec], start: u64, tile_cap: u64) -> u64 {
let n: u64 = rows.len() as u64;
if start >= n {
return n;
}
let mut at: u64 = start;
let mut bytes: u64 = 0;
while at < n {
let step: u64 = (rows[at as usize].len as u64).wrapping_add(1);
if step > tile_cap.wrapping_sub(bytes) {
break;
}
bytes = bytes.wrapping_add(step);
at = at.wrapping_add(1);
}
at
}

/// Materializes plain-byte records of length `<= 8` directly from `LineRec.key` without
/// dereferencing `data` (valid only when `Stripe.all_le8` holds and keys were not repacked).
pub(crate) fn eng_gather_prefix8(rows: &[LineRec], start_at: u64, delim: u8, rev_mask: u64, tile_cap: u64, dst: &mut [u8]) -> (u64, u64) {
let rn: u64 = rows.len() as u64;
let dn: u64 = dst.len() as u64;
if start_at >= rn || tile_cap == 0 || tile_cap > dn || dn.wrapping_sub(tile_cap) < ENG_GATHER_SLOP {
return (start_at, 0);
}
let mut i: u64 = start_at;
let mut pos: u64 = 0;
let fast_lim: u64 = if tile_cap >= 16 {
tile_cap.wrapping_sub(16)
} else {
0
};
while i < rn && pos <= fast_lim {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
if len > 8 {
break;
}
store_u64_le(dst, pos, (r.key ^ rev_mask).swap_bytes());
dst[pos.wrapping_add(len) as usize] = delim;
pos = pos.wrapping_add(len.wrapping_add(1));
i = i.wrapping_add(1);
}
while i < rn && pos < tile_cap {
let r: LineRec = rows[i as usize];
let len: u64 = r.len as u64;
if len > 8 || len >= tile_cap.wrapping_sub(pos) {
break;
}
store_u64_le(dst, pos, (r.key ^ rev_mask).swap_bytes());
dst[pos.wrapping_add(len) as usize] = delim;
pos = pos.wrapping_add(len.wrapping_add(1));
i = i.wrapping_add(1);
}
(i, pos)
}

pub(crate) fn eng_emit_prefix8(rows: &[LineRec], delim: u8, rev_mask: u64, tile_cap: u64, tiles: &mut [GatherSlot], sink: &mut OutSink) -> Result<(), SortFault> {
if tiles[0].buf.is_empty() {
tiles[0].buf = vec![0; (tile_cap + ENG_GATHER_SLOP) as usize];
}
let cap_full: u64 = tiles[0].buf.len() as u64;
let mut at: u64 = 0;
while at < rows.len() as u64 {
let (next_at, written): (u64, u64) = {
let dst = &mut tiles[0].buf[..cap_full as usize];
eng_gather_prefix8(rows, at, delim, rev_mask, tile_cap, dst)
};
if written > 0 {
io_sink_write_direct(sink, &tiles[0].buf[..written as usize])?;
at = next_at;
} else {
break;
}
}
Ok(())
}

pub(crate) fn eng_emit_stripe(data: &[u8], rows: &[LineRec], delim: u8, tile_cap: u64, tiles: &mut [GatherSlot], sink: &mut OutSink) -> Result<(), SortFault> {
if tiles.is_empty() || rows.len() < 256 {
for &r in rows.iter() {
io_sink_write_line(sink, data, r.off as u64, r.len as u64, delim)?;
}
return Ok(());
}
let mut at: u64 = 0;
let parallel_ok: bool = tiles.len() > 1 && rows.len() >= 4096;
if !parallel_ok {
if tiles[0].buf.is_empty() {
tiles[0].buf = vec![0; (tile_cap + ENG_GATHER_SLOP) as usize];
}
let cap_full: u64 = tiles[0].buf.len() as u64;
while at < rows.len() as u64 {
let (next_at, written): (u64, u64) = {
let dst = &mut tiles[0].buf[..cap_full as usize];
eng_gather_fill_1t(data, rows, at, delim, tile_cap, dst)
};
if written > 0 {
io_sink_write_direct(sink, &tiles[0].buf[..written as usize])?;
at = next_at;
} else {
let r = rows[at as usize];
io_sink_write_line(sink, data, r.off as u64, r.len as u64, delim)?;
at += 1;
}
}
return Ok(());
}
while at < rows.len() as u64 {
let limit: u64 = tiles.len() as u64;
let mut used: u64 = 0;
while used < limit && at < rows.len() as u64 {
let lo = at;
at = eng_tile_end(rows, lo, tile_cap);
if at == lo {
break;
}
if tiles[used as usize].buf.is_empty() {
tiles[used as usize].buf = vec![0; (tile_cap + ENG_GATHER_SLOP) as usize];
}
tiles[used as usize].lo = lo;
tiles[used as usize].hi = at;
used += 1;
}
if used == 0 {
let r = rows[at as usize];
io_sink_write_line(sink, data, r.off as u64, r.len as u64, delim)?;
at += 1;
continue;
}
if used == 1 {
eng_gather_slot(data, rows, delim, &mut tiles[0]);
io_sink_write_direct(sink, &tiles[0].buf[..tiles[0].written as usize])?;
} else {
rt::tasks::par_for_chunks_mut::<GatherSlot>(&mut tiles[..used as usize], 1, |_i, tile| eng_gather_slot(data, rows, delim, &mut tile[0]));
for j in 0..used {
io_sink_write_direct(sink, &tiles[j as usize].buf[..tiles[j as usize].written as usize])?;
}
}
}
Ok(())
}

/// Emits `data`'s records in reverse order without an index, using parallel gather tiles
/// for large multi-worker runs and a single reusable SIMD-copy tile on 1T runs.
pub(crate) fn eng_emit_reversed(data: &[u8], delim: u8, workers: u64, sink: &mut OutSink) -> Result<(), SortFault> {
if data.is_empty() {
return Ok(());
}
let tile_cap: u64 = if workers > 1 && data.len() >= 4_194_304 {
EMIT_TILE
} else {
rdx_min(IO_OUT_CAP, data.len() as u64 + 1)
};
let count: u64 = if workers > 1 && data.len() >= 4_194_304 {
rdx_min(workers, data.len() as u64 / EMIT_TILE)
} else if data.len() >= 4096 {
1
} else {
0
};
let mut at = data.len() as u64;
if count == 0 {
while at > 0 {
let end = if data[(at - 1) as usize] == delim {
at - 1
} else {
at
};
let start = rdx_prev_line_start(data, 0, end, delim);
io_sink_write_line(sink, data, start, end - start, delim)?;
at = start;
}
return Ok(());
}
let mut tiles: Vec<GatherSlot> = Vec::with_capacity(count as usize);
for _i in 0..count {
tiles.push(GatherSlot { lo: 0, hi: 0, written: 0, buf: Bytes::new() });
}
let cap = tile_cap - 1;
while at > 0 {
let mut used: u64 = 0;
while used < tiles.len() as u64 && at > 0 {
let hi = at;
let lo: u64 = if hi <= cap {
0
} else {
let d = rt::bytes::find_byte(data, hi - cap, hi, delim);
if d < hi {
d + 1
} else {
hi
}
};
if lo >= hi {
break;
}
if tiles[used as usize].buf.is_empty() {
tiles[used as usize].buf = vec![0; (tile_cap + ENG_GATHER_SLOP) as usize];
}
tiles[used as usize].lo = lo;
tiles[used as usize].hi = hi;
used += 1;
at = lo;
}
if used == 0 {
let end = if data[(at - 1) as usize] == delim {
at - 1
} else {
at
};
let start = rdx_prev_line_start(data, 0, end, delim);
io_sink_write_line(sink, data, start, end - start, delim)?;
at = start;
continue;
}
if used == 1 {
let t_lo = tiles[0].lo;
let t_hi = tiles[0].hi;
let t_cap = tiles[0].buf.len() as u64;
let w: u64 = {
let dst = &mut tiles[0].buf[..t_cap as usize];
eng_gather_rev_into(data, t_lo, t_hi, delim, dst)
};
io_sink_write_direct(sink, &tiles[0].buf[..w as usize])?;
} else {
let slice = &mut tiles;
rt::tasks::par_for_chunks_mut::<GatherSlot>(&mut slice[..used as usize], 1, |_i, tile| {
let t_lo = tile[0].lo;
let t_hi = tile[0].hi;
let t_cap = tile[0].buf.len() as u64;
let w: u64 = {
let dst = &mut tile[0].buf[..t_cap as usize];
eng_gather_rev_into(data, t_lo, t_hi, delim, dst)
};
tile[0].written = w;
});
for j in 0..used {
io_sink_write_direct(sink, &tiles[j as usize].buf[..tiles[j as usize].written as usize])?;
}
}
}
Ok(())
}

pub(crate) fn eng_emit_sorted(data: &[u8], run: &SortedRun, opts: &Options, sink: &mut OutSink) -> Result<(), SortFault> {
let delim = types_delim(opts);
let SortedRun::Indexed(stripes) = run else {
match run {
SortedRun::Reversed(workers) => eng_emit_reversed(data, delim, *workers, sink)?,
_ => {
io_sink_write(sink, data)?;
if !data.is_empty() && data[data.len() - 1] != delim {
rt::push_byte(&mut sink.buf, delim);
}
},
}
return Ok(());
};
let mut total_rows: u64 = 0;
for i in 0..stripes.len() as u64 {
total_rows += stripes[i as usize].rows.len() as u64;
}
let parallel: bool = stripes.len() > 1 && data.len() >= 4_194_304;
let tile_cap: u64 = if parallel {
EMIT_TILE
} else {
rdx_min(IO_OUT_CAP, data.len() as u64 + 1)
};
let count: u64 = if parallel {
rdx_min(rdx_min(stripes.len() as u64, ENG_MAX_WORKERS), data.len() as u64 / EMIT_TILE)
} else if total_rows >= 256 {
1
} else {
0
};
let mut tiles: Vec<GatherSlot> = Vec::with_capacity(count as usize);
for _i in 0..count {
tiles.push(GatherSlot { lo: 0, hi: 0, written: 0, buf: Bytes::new() });
}
let rev_mask: u64 = if opts.global.reverse {
u64::MAX
} else {
0
};
for i in 0..stripes.len() as u64 {
if stripes[i as usize].all_le8 && stripes[i as usize].rows.len() >= 256 && !tiles.is_empty() && tile_cap >= 9 {
eng_emit_prefix8(&stripes[i as usize].rows, delim, rev_mask, tile_cap, &mut tiles, sink)?;
} else {
eng_emit_stripe(data, &stripes[i as usize].rows, delim, tile_cap, &mut tiles, sink)?;
}
}
Ok(())
}

/// Whether a key comparison means "out of order" under `-c` / `-C`: a strictly greater key,
/// or an equal key when `-u` forbids duplicates.
#[inline]
pub(crate) fn eng_disorder(ord: Ordering, unique: bool) -> bool {
if matches!(ord, Ordering::Greater) {
return true;
}
if matches!(ord, Ordering::Equal) {
return unique;
}
false
}

/// Writes GNU `sort`'s disorder line to stderr: program, input label, 1-based line number,
/// and the offending record's own bytes followed by the record delimiter.
pub(crate) fn eng_diagnose(prog: &str, label: &str, line_no: u64, line: &[u8], delim: u8) {
let mut msg: Bytes = Bytes::with_capacity(96);
rt::push_bytes(&mut msg, prog.as_bytes());
rt::push_bytes(&mut msg, ": ".as_bytes());
rt::push_bytes(&mut msg, label.as_bytes());
rt::push_byte(&mut msg, b':');
rt::bytes::bytes_::push_u64(&mut msg, line_no);
rt::push_bytes(&mut msg, ": disorder: ".as_bytes());
rt::push_bytes(&mut msg, line);
if delim == b'\n' {
let utf8: Option<Str> = bytes_to_str(&msg).ok();
if let Some(s) = &utf8 {
rt::sys::stdio::eprintln(s);
return;
}
}
rt::push_byte(&mut msg, delim);
rt::os::write_stderr(&msg);
}

/// Plain-byte disorder check matching `cmp_slices_full` when no keys or modifiers apply.
#[inline]
pub(crate) fn eng_plain_disorder(prev: &[u8], line: &[u8], reverse: bool, unique: bool) -> bool {
let ord = cmp_bytes_fast(prev, line);
if matches!(ord, Ordering::Equal) {
return unique;
}
if reverse {
matches!(ord, Ordering::Less)
} else {
matches!(ord, Ordering::Greater)
}
}

/// Reports a disorder when `-c` is active and returns GNU `sort`'s exit status `1`.
pub(crate) fn eng_report_disorder(label: &str, line_no: u64, line: &[u8], delim: u8, opts: &Options) -> u8 {
if matches!(opts.check, CheckMode::Diagnose) {
eng_diagnose(&opts.prog_name, label, line_no, line, delim);
}
1
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CheckState {
pub(crate) has_prev: bool,
pub(crate) prev_lo: u64,
pub(crate) prev_hi: u64,
pub(crate) start: u64,
pub(crate) scan: u64,
pub(crate) line_no: u64,
}

/// Checks every complete record in `data` from `st.start` (resuming delimiter search at
/// `st.scan`), plus an unterminated trailing record when `eof` is true. Returns `1` on disorder.
pub(crate) fn eng_check_window(data: &[u8], eof: bool, label: &str, delim: u8, plain: bool, opts: &Options, st: &mut CheckState) -> u8 {
let n = data.len() as u64;
let unique = opts.unique;
let mut has_prev = st.has_prev;
let mut prev_lo = st.prev_lo;
let mut prev_hi = st.prev_hi;
let mut start = st.start;
let mut scan = st.scan;
let mut line_no = st.line_no;
if plain {
let reverse = opts.global.reverse;
while start < n {
let end = rt::bytes::find_byte(data, scan, n, delim);
if end == n && !eof {
break;
}
line_no += 1;
if has_prev && eng_plain_disorder(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..end as usize], reverse, unique) {
return eng_report_disorder(label, line_no, &data[start as usize..end as usize], delim, opts);
}
has_prev = true;
prev_lo = start;
prev_hi = end;
start = end + 1;
scan = start;
}
} else {
while start < n {
let end = rt::bytes::find_byte(data, scan, n, delim);
if end == n && !eof {
break;
}
line_no += 1;
if has_prev && eng_disorder(cmp_slices_full(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..end as usize], opts), unique) {
return eng_report_disorder(label, line_no, &data[start as usize..end as usize], delim, opts);
}
has_prev = true;
prev_lo = start;
prev_hi = end;
start = end + 1;
scan = start;
}
}
st.has_prev = has_prev;
st.prev_lo = prev_lo;
st.prev_hi = prev_hi;
st.start = start;
st.scan = scan;
st.line_no = line_no;
0
}

/// Minimum buffer size before `-c` / `-C` fans out across worker threads.
pub(crate) const ENG_CHECK_PAR_MIN: u64 = 524_288;

/// Non-plain stripe ordering check for `-c` / `-C`.
pub(crate) fn eng_check_stripe_general(data: &[u8], lo: u64, hi: u64, delim: u8, opts: &Options, stop: &Atomic<u64>, slot: u64) -> StripeCheck {
let mut start = lo;
let mut lines: u64 = 0;
let mut has_prev = false;
let mut prev_lo: u64 = 0;
let mut prev_hi: u64 = 0;
let unique = opts.unique;
while start < hi {
if (lines & 255) == 0 && stop.load(rt::sync::Ordering::Relaxed) <= slot {
return StripeCheck { lines, bad: true, bad_lo: 0, bad_hi: 0, bad_line: 0 };
}
let end = rt::bytes::find_byte(data, start, hi, delim);
lines += 1;
if has_prev && eng_disorder(cmp_slices_full(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..end as usize], opts), unique) {
rdx_stop_mark(stop, slot + 1);
return StripeCheck { lines, bad: true, bad_lo: start, bad_hi: end, bad_line: lines };
}
has_prev = true;
prev_lo = start;
prev_hi = end;
start = end + 1;
}
StripeCheck { lines, bad: false, bad_lo: 0, bad_hi: 0, bad_line: 0 }
}

/// Checks up to `pairs` adjacent records following the already-located first delimiter
/// `first` at the start of `data` with the general comparator.
pub(crate) fn eng_pairs_after_general(data: &[u8], first: u64, delim: u8, opts: &Options, pairs: u64) -> bool {
let n = data.len() as u64;
if first >= n {
return false;
}
let mut prev_lo: u64 = 0;
let mut prev_hi = first;
let mut start = first + 1;
let mut seen: u64 = 0;
while seen < pairs && start < n {
let end = rt::bytes::find_byte(data, start, n, delim);
if eng_disorder(cmp_slices_full(&data[prev_lo as usize..prev_hi as usize], &data[start as usize..end as usize], opts), opts.unique) {
return true;
}
if end >= n {
return false;
}
prev_lo = start;
prev_hi = end;
start = end + 1;
seen += 1;
}
false
}

/// Checks a contiguous buffer (such as a read-only file mapping) for `-c` / `-C`.
pub(crate) fn eng_check_data(data: &[u8], label: &str, opts: &Options) -> u8 {
if data.is_empty() {
return 0;
}
let delim = types_delim(opts);
let plain = opts.keys.is_empty() && types_is_plain_byte(opts.global);
let reverse = opts.global.reverse;
let unique = opts.unique;
let w = if data.len() as u64 >= ENG_CHECK_PAR_MIN {
rdx_min(eng_effective_workers(opts), data.len() as u64 / (ENG_CHECK_PAR_MIN / 2))
} else {
1
};
let first = if w > 1 {
rdx_find_byte_par(data, delim, w)
} else {
0
};
if w > 1 && first >= data.len() as u64 - 1 {
return 0;
}
let early = w > 1 && (if plain {
rdx_pairs_after_plain(data, 0, first, data.len() as u64, delim, reverse, unique, 4)
} else {
eng_pairs_after_general(data, first, delim, opts, 4)
});
if w <= 1 || early {
if plain {
let stop = rt::Atomic::<u64>::new(u64::MAX);
let res = rdx_stripe_check_plain(data, 0, data.len() as u64, delim, reverse, unique, &stop, 0, true);
let _ = stop.into_inner();
return if res.bad {
eng_report_disorder(label, res.bad_line, &data[res.bad_lo as usize..res.bad_hi as usize], delim, opts)
} else {
0
};
}
let mut st = CheckState { has_prev: false, prev_lo: 0, prev_hi: 0, start: 0, scan: 0, line_no: 0 };
return eng_check_window(data, true, label, delim, false, opts, &mut st);
}
let cuts = rdx_split(data, delim, w, first);
let stop = rt::Atomic::<u64>::new(u64::MAX);
// SAFETY: `StripeCheck` has only numbers and `bool`s, and all of them are zero.
let mut results: Vec<StripeCheck> = unsafe { rt::zeroed(rdx_check_empty(), w as usize) };
rt::tasks::par_for_chunks_mut::<StripeCheck>(&mut results, 1, |i, slot| {
let lo = cuts[i as usize];
let hi = cuts[(i + 1) as usize];
if lo < hi {
slot[0] = if plain {
rdx_stripe_check_plain(data, lo, hi, delim, reverse, unique, &stop, i, false)
} else {
eng_check_stripe_general(data, lo, hi, delim, opts, &stop, i)
};
}
});
let _ = stop.into_inner();
let mut has_prev = false;
let mut prev_lo: u64 = 0;
let mut prev_hi: u64 = 0;
let mut total: u64 = 0;
for i in 0..w {
let lo = cuts[i as usize];
let hi = cuts[(i + 1) as usize];
if lo >= hi {
continue;
}
if has_prev {
let first_end = rt::bytes::find_byte(data, lo, hi, delim);
let bad = if plain {
eng_plain_disorder(&data[prev_lo as usize..prev_hi as usize], &data[lo as usize..first_end as usize], reverse, unique)
} else {
eng_disorder(cmp_slices_full(&data[prev_lo as usize..prev_hi as usize], &data[lo as usize..first_end as usize], opts), unique)
};
if bad {
return eng_report_disorder(label, total + 1, &data[lo as usize..first_end as usize], delim, opts);
}
}
let r = results[i as usize];
if r.bad {
return eng_report_disorder(label, total + r.bad_line, &data[r.bad_lo as usize..r.bad_hi as usize], delim, opts);
}
total += r.lines;
let last_end = if data[(hi - 1) as usize] == delim {
hi - 1
} else {
hi
};
prev_lo = rdx_prev_line_start(data, lo, last_end, delim);
prev_hi = last_end;
has_prev = true;
}
0
}

/// Compare adjacent records directly inside the same input window. Retain
/// just the previous record and a possible partial line across refills.
/// `scan` skips the already-searched bytes of a giant partial record.
pub(crate) fn eng_check_input(src: ExtIn, label: &str, opts: &Options) -> Result<u8, SortFault> {
let mut src_scope = Scoped::new(src, ext_close_input);
let src = &mut *src_scope;
let delim = types_delim(opts);
let plain = opts.keys.is_empty() && types_is_plain_byte(opts.global);
let mut buf = Bytes::with_capacity(ENG_READ_CHUNK as usize);
let mut st = CheckState { has_prev: false, prev_lo: 0, prev_hi: 0, start: 0, scan: 0, line_no: 0 };
loop {
let got = ext_read_input(src, &mut buf)?;
let eof = got == 0;
if eng_check_window(&buf, eof, label, delim, plain, opts, &mut st) != 0 {
return Ok(1);
}
if eof {
return Ok(0);
}
if st.has_prev {
buf.drain(..st.prev_lo as usize);
st.start -= st.prev_lo;
st.prev_hi -= st.prev_lo;
st.prev_lo = 0;
}
st.scan = buf.len() as u64;
}
}

/// The one input `-c` / `-C` reads: standard input, or the file this run opens.
pub(crate) fn eng_check_src(path: &OsPath, label: &str) -> Result<ExtIn, SortFault> {
let fd = match rt::sys::fs::open_os(path, OpenHow::Read) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: open failed: ", &label, &": ", &kind]))), };
Ok(ExtIn::File(fd))
}

pub(crate) fn eng_check_inputs(opts: &Options) -> Result<u8, SortFault> {
let is_stdin: bool = opts.files.is_empty() || opts.files[0].is_dash();
let label_own__;
let label: &str = if is_stdin {
"-"
} else {
label_own__ = opts.files[0].display_safe();
&*label_own__
};
if !is_stdin {
let st_opt: Option<Stat> = rt::sys::fs::stat_os(&opts.files[0]).ok();
if let Some(st) = st_opt && matches!(st.kind, FileKind::File) && st.len >= ENG_CHECK_MMAP_MIN {
let map_opt: Option<ReadMap> = rt::sys::fs::mmap_ro_os(&opts.files[0]).ok();
match map_opt {
Some(m) => {
let map: ReadMap = m;
let end_32__: rt::Flow<std::convert::Infallible, _, std::convert::Infallible, std::convert::Infallible> = 'defer_32: {
let code: u8 = eng_check_data(rt::ReadMap::view_of(&map), label, opts);
break 'defer_32 rt::Flow::Return(Ok(code));
};
{
let _closed: bool = match 'try_33: {
match rt::ReadMap::close(map) { Ok(v) => v, Err(e) => break 'try_33 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };

}
match end_32__ {
rt::Flow::Return(v) => return v,
}
},
None => {},
}
}
}
let src: ExtIn = if is_stdin {
ExtIn::Stdin
} else {
eng_check_src(&opts.files[0], label)?
};
eng_check_input(src, label, opts)
}
