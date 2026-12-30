//! `apps/bsort/external.blood`.
use crate::*;

pub(crate) const EXT_SIG_POLL_MASK: u64 = 65535;

pub(crate) const EXT_WINDOW: u64 = 65_536;

pub(crate) const EXT_WINDOW_MERGE: u64 = 262_144;

pub(crate) const EXT_DEAD: u64 = u64::MAX;

/// Default single-run budget ceiling (512 MiB), also used before probing and when RAM is unknown.
pub(crate) const EXT_BASE_CHUNK: u64 = 536_870_912;

/// Hard ceiling on a single mapped indexed run (4 GiB - 64 KiB): 64 KiB-aligned and strictly below
/// `std.u32.MAX` so `LineRec.off` and `LineRec.len` never overflow `u32`.
pub(crate) const EXT_MAX_CHUNK: u64 = 0xFFFF_0000;

/// Hard ceiling on a buffered streaming run (2 GiB): keeps `RunWindow.buf`'s 2x growth from
/// `EXT_WINDOW` (64 KiB) strictly below `std/rt/buf`'s 4 GiB `realloc` cutoff.
pub(crate) const EXT_MAX_BUF_CHUNK: u64 = 0x8000_0000;

/// Largest power of two `<= min(cap, EXT_MAX_BUF_CHUNK)` (or `cap` when `<= EXT_WINDOW`) so
/// `RunWindow.buf` doubling never overshoots the probed RAM cap or triggers a 4 GiB copy-alloc.
pub(crate) fn ext_buf_chunk_cap(cap: u64) -> u64 {
let lim = rdx_min(cap, EXT_MAX_BUF_CHUNK);
if lim <= EXT_WINDOW {
return lim;
}
let mut p: u64 = EXT_WINDOW;
while p <= lim / 2 {
p *= 2;
}
p
}

/// One merge input. Standard input is the process's own descriptor; a file this run
/// opened is a linear `Fd` that exactly one path spends, so no `-1` stands in for stdin
/// and no closed reader can look open.
#[derive(Debug)]
pub(crate) enum ExtIn {
Stdin,
File(Fd),
}

#[derive(Debug)]
pub(crate) struct RunReader {
pub(crate) src: ExtIn,
pub(crate) bytes: Bytes,
pub(crate) lo: u64,
pub(crate) hi: u64,
pub(crate) next: u64,
pub(crate) eof: bool,
}

/// Only these words go up the tree (16 bytes, power-of-two stride). The slot is
/// the input rank (stability tie-breaker); `EXT_DEAD` marks an exhausted input.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunHead {
pub(crate) key: u64,
pub(crate) slot: u64,
}

#[inline(always)]
pub(crate) fn ext_head_dead() -> RunHead {
RunHead { key: u64::MAX, slot: EXT_DEAD }
}

/// Polls the active signal watcher (if any) without blocking, failing with
/// `SortFault.Interrupted` when a watched signal has arrived so every caller's `defer` removes
/// temp files before termination.
pub(crate) fn sig_check(watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
if let Some(w) = watch {
let got: Option<Signal> = match rt::sys::signals::try_recv(w) { Ok(v) => v, Err(IoError { .. }) => None, };
if let Some(sig) = got {
return Err(SortFault::Interrupted(sig));
}
};
Ok(())
}

/// Opens path read-only, or answers standard input, which the process owns.
pub(crate) fn ext_open_input(path: &OsPath) -> Result<ExtIn, SortFault> {
if path.is_dash() {
return Ok(ExtIn::Stdin);
}
let shown: Str = path.display_safe();
let fd: Fd = match rt::sys::fs::open_os(path, OpenHow::Read) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot read: ", &shown, &": ", &kind]))), };
Ok(ExtIn::File(fd))
}

/// Spends one input: a descriptor this run opened is closed, standard input is left alone.
pub(crate) fn ext_close_input(src: ExtIn) {
match src {
ExtIn::File(fd) => rt::sys::close_quiet(fd),
ExtIn::Stdin => {},
}
}

/// Spends one reader's descriptor.
pub(crate) fn ext_close_reader(r: RunReader) {
let RunReader { src, .. } = r;
ext_close_input(src);
}

/// Spends every descriptor still owned by readers.
pub(crate) fn ext_close_readers(readers: Vec<RunReader>) {
readers.into_iter().for_each(|r: RunReader| ext_close_reader(r));
}

/// Appends one read of an owned file descriptor onto into; 0 means end of file. The
/// descriptor stays with the reader, so this only borrows it.
pub(crate) fn ext_read_fd(fd: Fd, into: &mut Bytes) -> Result<u64, SortFault> {
let got: u64 = rt::sys::fs::read_some(fd, into).map_err(|_| SortFault::Io(Str::lit("hsort: read failed")))?;
Ok(got)
}

/// Appends one read of an input onto into; 0 means end of input.
pub(crate) fn ext_read_input(src: &ExtIn, into: &mut Bytes) -> Result<u64, SortFault> {
match src {
ExtIn::Stdin => ext_read_stdin(into),
ExtIn::File(fd) => ext_read_fd(*fd, into),
}
}

/// Appends one read of standard input onto into; 0 means end of input.
pub(crate) fn ext_read_stdin(into: &mut Bytes) -> Result<u64, SortFault> {
let got: u64 = rt::sys::stdio::read_in(into).map_err(|_| SortFault::Io(Str::lit("hsort: read failed on standard input")))?;
Ok(got)
}

/// Reuse the existing window until it runs dry. Move only a partial final
/// record, at most once per refill, resuming the scan at the first new byte.
/// A record wider than the window grows its own reader, not the whole tree.
pub(crate) fn ext_advance(r: &mut RunReader, slot: u64, delim: u8, plan: Primary, window: u64, watch: &Option<SignalWatcher>, filter_buf: &mut Bytes) -> Result<RunHead, SortFault> {
r.lo = r.next;
let mut start = r.lo;
loop {
let end = r.bytes.len() as u64;
let at = rt::bytes::find_byte(&r.bytes, start, end, delim);
if at < end || (r.eof && r.lo < end) {
r.hi = at;
r.next = if at < end {
at + 1
} else {
at
};
let key = rdx_key(&r.bytes[r.lo as usize..at as usize], plan, filter_buf);
return Ok(RunHead { key, slot });
}
if r.eof {
return Ok(ext_head_dead());
}
sig_check(watch)?;
if r.lo > 0 {
if r.bytes.capacity() as u64 > window * 2 && end - r.lo < window {
let mut fresh = Bytes::with_capacity(window as usize);
rt::push_bytes(&mut fresh, &r.bytes[r.lo as usize..end as usize]);
r.bytes = fresh;
} else {
r.bytes.drain(..r.lo as usize);
}
r.lo = 0;
}
start = r.bytes.len() as u64;
let got = ext_read_input(&r.src, &mut r.bytes)?;
if got == 0 {
r.eof = true;
}
}
}

#[inline]
pub(crate) fn ext_line(r: &RunReader) -> &[u8] {
&r.bytes[r.lo as usize..r.hi as usize]
}

/// O(1) in the common case. No reparsing or re-extracting keys for
/// different words. Stable ranks never reverse, even with global -r.
#[inline]
pub(crate) fn ext_winner(a: RunHead, b: RunHead, readers: &[RunReader], opts: &Options) -> RunHead {
if a.slot == EXT_DEAD {
return b;
}
if b.slot == EXT_DEAD {
return a;
}
if a.key < b.key {
return a;
}
if a.key > b.key {
return b;
}
let ord = cmp_slices_full(ext_line(&readers[a.slot as usize]), ext_line(&readers[b.slot as usize]), opts);
if matches!(ord, Ordering::Less) || (matches!(ord, Ordering::Equal) && a.slot < b.slot) {
a
} else {
b
}
}

/// Cold tie-breaker for `ext_plain_loses` when `a.key == b.key` (including `EXT_DEAD`).
#[cold]
pub(crate) fn ext_plain_loses_tie(a: RunHead, b: RunHead, readers: &[RunReader], reverse: bool) -> bool {
if a.slot == EXT_DEAD {
return true;
}
if b.slot == EXT_DEAD {
return false;
}
let rn: u64 = readers.len() as u64;
if a.slot >= rn || b.slot >= rn {
return a.slot > b.slot;
}
if readers[a.slot as usize].lo > readers[a.slot as usize].hi || readers[a.slot as usize].hi > readers[a.slot as usize].bytes.len() as u64 {
return a.slot > b.slot;
}
if readers[b.slot as usize].lo > readers[b.slot as usize].hi || readers[b.slot as usize].hi > readers[b.slot as usize].bytes.len() as u64 {
return a.slot > b.slot;
}
let ord: Ordering = cmp_bytes_fast(ext_line(&readers[a.slot as usize]), ext_line(&readers[b.slot as usize]));
let eff: Ordering = if reverse {
ord.reverse()
} else {
ord
};
matches!(eff, Ordering::Greater) || (matches!(eff, Ordering::Equal) && a.slot > b.slot)
}

/// Returns `true` when `b` beats `a` in plain-byte merge order (smaller slot wins ties).
#[inline(always)]
pub(crate) fn ext_plain_loses(a: RunHead, b: RunHead, readers: &[RunReader], reverse: bool) -> bool {
if a.key != b.key {
return a.key > b.key;
}
ext_plain_loses_tie(a, b, readers, reverse)
}

/// Cold refill path for plain-byte merge when no delimiter remains in `r.bytes[r.next..]`.
#[cold]
pub(crate) fn ext_advance_plain_slow(r: &mut RunReader, slot: u64, delim: u8, rev_mask: u64, window: u64, watch: &Option<SignalWatcher>) -> Result<RunHead, SortFault> {
let init_end: u64 = r.bytes.len() as u64;
if r.next > init_end {
r.next = init_end;
}
r.lo = r.next;
let mut start: u64 = r.lo;
loop {
let end: u64 = r.bytes.len() as u64;
let at: u64 = if start < end {
rt::bytes::find_byte(&r.bytes, start, end, delim)
} else {
end
};
if at < end || (r.eof && r.lo < end) {
r.hi = at;
r.next = if at < end {
at.wrapping_add(1)
} else {
at
};
let key: u64 = rdx_bytes_in(&r.bytes, r.lo, at.wrapping_sub(r.lo)) ^ rev_mask;
return Ok(RunHead { key, slot });
}
if r.eof {
return Ok(ext_head_dead());
}
sig_check(watch)?;
if r.lo > 0 {
if window > 0 && window <= u64::MAX / 2 && r.bytes.capacity() as u64 > window.wrapping_mul(2) && end.wrapping_sub(r.lo) < window {
let mut fresh = Bytes::with_capacity(window as usize);
rt::push_bytes(&mut fresh, &r.bytes[r.lo as usize..end as usize]);
r.bytes = fresh;
} else {
r.bytes.drain(..r.lo as usize);
}
r.lo = 0;
}
start = r.bytes.len() as u64;
let got: u64 = ext_read_input(&r.src, &mut r.bytes)?;
if got == 0 {
r.eof = true;
}
}
}

/// Power-of-two loser-tree merge for `2..=64` pre-primed plain-byte inputs with inline SIMD
/// scanning and 32-byte wild-copy output buffering.
pub(crate) fn ext_merge_plain_loop(readers: &mut Vec<RunReader>, heads: &[RunHead], k: u64, opts: &Options, window: u64, sink: &mut OutSink, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
if k < 2 || k > 64 || k > readers.len() as u64 || (heads.len() as u64) < k {
return Ok(());
}
let delim: u8 = types_delim(opts);
let reverse: bool = opts.global.reverse;
let rev_mask: u64 = if reverse {
u64::MAX
} else {
0
};
let unique: bool = opts.unique;
let dead: RunHead = ext_head_dead();
let mut p: u64 = 2;
while p < k {
p <<= 1u64;
}
let mut win: [RunHead; 128] = [dead; 128];
let mut losers: [RunHead; 64] = [dead; 64];
for i in 0u64..k {
let h: RunHead = heads[i as usize];
if h.slot == i && readers[i as usize].lo <= readers[i as usize].hi && readers[i as usize].hi <= readers[i as usize].bytes.len() as u64 {
win[p.wrapping_add(i) as usize] = h;
}
}
let mut build_t: u64 = p;
while build_t > 1 {
build_t = build_t.wrapping_sub(1);
let a: RunHead = win[(build_t << 1u64) as usize];
let b: RunHead = win[(build_t << 1u64).wrapping_add(1) as usize];
if ext_plain_loses(a, b, readers, reverse) {
win[build_t as usize] = b;
losers[build_t as usize] = a;
} else {
win[build_t as usize] = a;
losers[build_t as usize] = b;
}
}
let mut champ: RunHead = win[1];
let out_cap: u64 = IO_OUT_CAP;
let out_total: u64 = out_cap.wrapping_add(128);
let mut out_buf: Bytes = vec![0; out_total as usize];
let mut out_pos: u64 = 0;
let mut prev: Bytes = Bytes::new();
let mut has_prev: bool = false;
let mut prev_key: u64 = 0;
let mut steps: u64 = 0;
while champ.slot != EXT_DEAD {
if (steps & EXT_SIG_POLL_MASK) == 0 {
sig_check(watch)?;
}
if !unique && out_cap >= 64 && out_pos <= out_cap.wrapping_sub(64) {
let sig_rem: u64 = EXT_SIG_POLL_MASK.wrapping_add(1).wrapping_sub((steps & EXT_SIG_POLL_MASK));
let out_lim: u64 = out_cap.wrapping_sub(64);
let batch_lim: u64 = steps.wrapping_add(sig_rem);
{
let dst = &mut out_buf[..out_total as usize];
while steps < batch_lim && out_pos <= out_lim && champ.slot != EXT_DEAD {
let slot: u64 = champ.slot;
let src = &readers[slot as usize].bytes;
let lo: u64 = readers[slot as usize].lo;
let hi: u64 = readers[slot as usize].hi;
let src_n: u64 = src.len() as u64;
let next_at: u64 = readers[slot as usize].next;
if lo > hi || hi >= src_n || next_at != hi.wrapping_add(1) || hi.wrapping_sub(lo) > 63 || src_n < 128 || lo > src_n.wrapping_sub(64) || next_at > src_n.wrapping_sub(64) {
break;
}
let len: u64 = hi.wrapping_sub(lo);
let v0: U8x32 = U8x32::load(src, lo as usize);
if len < 31 {
v0.store(dst, out_pos as usize);
} else {
let extra: u64 = len.wrapping_sub(31);
let v1: U8x32 = U8x32::load(src, lo.wrapping_add(extra) as usize);
v0.store(dst, out_pos as usize);
v1.store(dst, out_pos.wrapping_add(extra) as usize);
}
let m0: u32 = U8x32::load(src, next_at as usize).eq(U8x32::splat(delim)).bitmask();
let found: u64 = if m0 != 0 {
next_at.wrapping_add(m0.trailing_zeros() as u32 as u64)
} else {
let m1: u32 = U8x32::load(src, next_at.wrapping_add(32) as usize).eq(U8x32::splat(delim)).bitmask();
if m1 != 0 {
next_at.wrapping_add(32).wrapping_add(m1.trailing_zeros() as u32 as u64)
} else {
break;
}
};
out_pos = out_pos.wrapping_add(len.wrapping_add(1));
steps = steps.wrapping_add(1);
let nlen: u64 = found.wrapping_sub(next_at);
let nraw: u64 = if nlen == 0 {
0
} else {
let nw: u64 = load_u64_be(src, next_at);
if nlen >= 8 {
nw
} else {
nw & u64::MAX.wrapping_shl(8u64.wrapping_sub(nlen).wrapping_mul(8) as u32)
}
};
readers[slot as usize].lo = next_at;
readers[slot as usize].hi = found;
readers[slot as usize].next = found.wrapping_add(1);
let mut cur: RunHead = RunHead { key: nraw ^ rev_mask, slot };
let rv = &*readers;
let mut t: u64 = p.wrapping_add(slot) >> 1u64;
while t > 0 {
let opp: RunHead = losers[t as usize];
if cur.key != opp.key {
let lose: bool = cur.key > opp.key;
let wk: u64 = if lose {
opp.key
} else {
cur.key
};
let ws: u64 = if lose {
opp.slot
} else {
cur.slot
};
let lk: u64 = if lose {
cur.key
} else {
opp.key
};
let ls: u64 = if lose {
cur.slot
} else {
opp.slot
};
losers[t as usize] = RunHead { key: lk, slot: ls };
cur = RunHead { key: wk, slot: ws };
} else if ext_plain_loses_tie(cur, opp, rv, reverse) {
losers[t as usize] = cur;
cur = opp;
}
t >>= 1u64;
}
champ = cur;
}
}
if champ.slot == EXT_DEAD {
break;
}
if out_pos > out_lim {
io_sink_write_direct(sink, &out_buf[..out_pos as usize])?;
out_pos = 0;
continue;
}
if steps == batch_lim {
continue;
}
}
steps = steps.wrapping_add(1);
let slot: u64 = champ.slot;
let ckey: u64 = champ.key;
let mut need_slow_write: bool = false;
let mut need_flush: bool = false;
let mut emit_lo: u64 = 0;
let mut emit_len: u64 = 0;
{
let r = &readers[slot as usize];
let src = &r.bytes[..];
let lo: u64 = r.lo;
let hi: u64 = r.hi;
let len: u64 = hi.wrapping_sub(lo);
let mut same: bool = false;
if unique && has_prev && prev_key == ckey {
same = rt::bytes::eq(&prev, &src[lo as usize..hi as usize]);
}
if !same {
let total: u64 = len.wrapping_add(1);
if len <= 63 && hi < src.len() as u64 && src.len() >= 64 && lo <= (src.len() as u64).wrapping_sub(64) {
if out_pos.wrapping_add(total) > out_cap {
need_flush = true;
emit_lo = lo;
emit_len = len;
} else {
let dst = &mut out_buf[..out_total as usize];
if len < 31 {
let v0: U8x32 = U8x32::load(src, lo as usize);
v0.store(dst, out_pos as usize);
} else {
let extra: u64 = len.wrapping_sub(31);
let v0: U8x32 = U8x32::load(src, lo as usize);
let v1: U8x32 = U8x32::load(src, lo.wrapping_add(extra) as usize);
v0.store(dst, out_pos as usize);
v1.store(dst, out_pos.wrapping_add(extra) as usize);
}
out_pos = out_pos.wrapping_add(total);
}
} else {
need_slow_write = true;
emit_lo = lo;
emit_len = len;
}
if unique {
prev.clear();
rt::push_bytes(&mut prev, &src[lo as usize..hi as usize]);
has_prev = true;
prev_key = ckey;
}
}
}
if need_flush {
io_sink_write_direct(sink, &out_buf[..out_pos as usize])?;
out_pos = 0;
let r = &readers[slot as usize];
let src = &r.bytes[..];
let dst = &mut out_buf[..out_total as usize];
if emit_len < 31 {
let v0: U8x32 = U8x32::load(src, emit_lo as usize);
v0.store(dst, 0);
} else {
let extra: u64 = emit_len.wrapping_sub(31);
let v0: U8x32 = U8x32::load(src, emit_lo as usize);
let v1: U8x32 = U8x32::load(src, emit_lo.wrapping_add(extra) as usize);
v0.store(dst, 0);
v1.store(dst, extra as usize);
}
out_pos = emit_len.wrapping_add(1);
} else if need_slow_write {
if out_pos > 0 {
io_sink_write_direct(sink, &out_buf[..out_pos as usize])?;
out_pos = 0;
}
let r = &readers[slot as usize];
io_sink_write_line(sink, &r.bytes, emit_lo, emit_len, delim)?;
}
let next_at: u64 = readers[slot as usize].next;
let buf_end: u64 = readers[slot as usize].bytes.len() as u64;
let mut cur: RunHead = if next_at < buf_end {
let view = &readers[slot as usize].bytes;
let rem: u64 = buf_end.wrapping_sub(next_at);
let found: u64 = if rem >= 64 {
let m0: u32 = U8x32::load(view, next_at as usize).eq(U8x32::splat(delim)).bitmask();
if m0 != 0 {
next_at.wrapping_add(m0.trailing_zeros() as u32 as u64)
} else {
let m1: u32 = U8x32::load(view, next_at.wrapping_add(32) as usize).eq(U8x32::splat(delim)).bitmask();
if m1 != 0 {
next_at.wrapping_add(32).wrapping_add(m1.trailing_zeros() as u32 as u64)
} else if rem == 64 {
buf_end
} else {
rt::bytes::find_byte(view, next_at.wrapping_add(64), buf_end, delim)
}
}
} else {
key_find_sep(view, next_at, buf_end, delim)
};
if found < buf_end {
let nkey: u64 = rdx_bytes_in(view, next_at, found.wrapping_sub(next_at)) ^ rev_mask;
readers[slot as usize].lo = next_at;
readers[slot as usize].hi = found;
readers[slot as usize].next = found.wrapping_add(1);
RunHead { key: nkey, slot }
} else {
ext_advance_plain_slow(&mut readers[slot as usize], slot, delim, rev_mask, window, watch)?
}
} else {
ext_advance_plain_slow(&mut readers[slot as usize], slot, delim, rev_mask, window, watch)?
};
let rv = &*readers;
let mut t: u64 = p.wrapping_add(slot) >> 1u64;
while t > 0 {
let opp: RunHead = losers[t as usize];
if ext_plain_loses(cur, opp, rv, reverse) {
losers[t as usize] = cur;
cur = opp;
}
t >>= 1u64;
}
champ = cur;
}
if out_pos > 0 {
io_sink_write_direct(sink, &out_buf[..out_pos as usize])?;
};
Ok(())
}

pub(crate) fn ext_read_window(opts: &Options, k: u64) -> u64 {
if opts.buffer_size == 0 {
return EXT_WINDOW_MERGE;
}
let size = opts.buffer_size / k / 2;
if size < rt::sys::READ_SPARE {
rt::sys::READ_SPARE
} else {
rdx_min(size, EXT_WINDOW_MERGE)
}
}

/// Leaves are `k..2*k`; each internal node caches the winner of its
/// children. Replaying only the winner's path needs one comparison per
/// level and handles non-power-of-two batches without padding.
pub(crate) fn ext_merge_paths(paths: &[OsPath], opts: &Options, sink: &mut OutSink, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
let k = paths.len() as u64;
if k == 0 {
return Ok(());
}
let plan = rdx_primary(opts);
let delim = types_delim(opts);
let window = ext_read_window(opts, k);
let readers: Vec<RunReader> = Vec::with_capacity(k as usize);
let mut readers_scope = Scoped::new(readers, ext_close_readers);
let readers = &mut *readers_scope;
if plan.plain && k >= 2 && k <= 64 {
let rev_mask: u64 = if opts.global.reverse {
u64::MAX
} else {
0
};
let dead: RunHead = ext_head_dead();
let mut heads: [RunHead; 64] = [dead; 64];
let mut seen_stdin: bool = false;
for i in 0..k {
sig_check(watch)?;
if paths[i as usize].is_dash() {
if seen_stdin {
readers.push(RunReader { src: ExtIn::Stdin, bytes: Bytes::new(), eof: true, lo: 0, hi: 0, next: 0 });
continue;
}
seen_stdin = true;
}
readers.push(RunReader { src: ext_open_input(&paths[i as usize])?, bytes: Bytes::with_capacity(window as usize), lo: 0, hi: 0, next: 0, eof: false });
heads[i as usize] = ext_advance_plain_slow(&mut readers[i as usize], i, delim, rev_mask, window, watch)?;
}
ext_merge_plain_loop(readers, &heads, k, opts, window, sink, watch)?;
return Ok(());
}
let mut tree = vec![ext_head_dead(); (2 * k) as usize];
let mut filter_buf: Bytes = Bytes::new();
let mut seen_stdin = false;
for i in 0..k {
sig_check(watch)?;
if paths[i as usize].is_dash() {
if seen_stdin {
readers.push(RunReader { src: ExtIn::Stdin, bytes: Bytes::new(), eof: true, lo: 0, hi: 0, next: 0 });
continue;
}
seen_stdin = true;
}
readers.push(RunReader { src: ext_open_input(&paths[i as usize])?, bytes: Bytes::with_capacity(window as usize), lo: 0, hi: 0, next: 0, eof: false });
tree[(k + i) as usize] = ext_advance(&mut readers[i as usize], i, delim, plan, window, watch, &mut filter_buf)?;
}
let mut parent = k;
while parent > 1 {
parent -= 1;
tree[parent as usize] = ext_winner(tree[(parent * 2) as usize], tree[(parent * 2 + 1) as usize], readers, opts);
}
let mut prev = Bytes::new();
let mut last: Option<u64> = None;
let mut steps: u64 = 0;
while tree[1].slot != EXT_DEAD {
if (steps & EXT_SIG_POLL_MASK) == 0 {
sig_check(watch)?;
}
steps += 1;
let head = tree[1];
let i = head.slot;
{
let r = &readers[i as usize];
let mut same = false;
if opts.unique && last == Some(head.key) {
same = matches!(cmp_slices_keys_only(&prev, ext_line(r), opts), Ordering::Equal);
}
if !same {
io_sink_write_line(sink, &r.bytes, r.lo, r.hi - r.lo, delim)?;
if opts.unique {
prev.clear();
rt::push_bytes(&mut prev, ext_line(r));
last = Some(head.key);
}
}
}
let mut at = k + i;
tree[at as usize] = ext_advance(&mut readers[i as usize], i, delim, plan, window, watch, &mut filter_buf)?;
while at > 1 {
at /= 2;
tree[at as usize] = ext_winner(tree[(at * 2) as usize], tree[(at * 2 + 1) as usize], readers, opts);
}
}
Ok(())
}

/// Only successfully created files belong to this cleanup set.
#[derive(Debug)]
pub(crate) struct TempSet {
pub(crate) fallback: OsPath,
pub(crate) pid: i32,
pub(crate) nonce: u64,
pub(crate) names: Vec<OsPath>,
pub(crate) levels: Vec<u64>,
pub(crate) next_dir: u64,
}

pub(crate) fn ext_temp_set(opts: &Options) -> TempSet {
let (pid, nonce) = rt::sys::fs::temp_seed("hsort");
let fallback: OsPath = if opts.temp_dirs.is_empty() {
rt::OsPath::from_str(&rt::sys::temp_dir())
} else {
rt::OsPath::new()
};
TempSet { fallback, pid, nonce, names: Vec::new(), levels: Vec::new(), next_dir: 0 }
}

pub(crate) fn ext_remove_files(temps: &TempSet) {
for name in temps.names.iter() {
let _ = match 'try_17: {
match rt::sys::fs::remove_os(name) { Ok(v) => v, Err(e) => break 'try_17 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}
}

/// Use private, exclusive files for every run and for overlapping output.
/// A second -T adds a directory to the round robin, as in GNU sort.
pub(crate) fn ext_temp(opts: &Options, temps: &mut TempSet) -> Result<(OsPath, OutSink), SortFault> {
let d = opts.temp_dirs.len() as u64;
let name: OsPath = if d == 0 {
rt::os::temp_name_bytes_in(rt::path::host_flavor(), temps.fallback.view_of(), b"hsort", temps.pid, temps.nonce)
} else {
rt::os::temp_name_bytes_in(rt::path::host_flavor(), opts.temp_dirs[temps.next_dir as usize].view_of(), b"hsort", temps.pid, temps.nonce)
};
temps.nonce = temps.nonce.wrapping_add(1);
if d > 0 {
temps.next_dir = temps.next_dir.wrapping_add(1) % d;
}
let out = io_sink_temp(&name)?;
temps.names.push(name.clone());
Ok((name, out))
}

/// Active `work_cap` passed to `rdx_sort` for skip-count gating. Before host memory has been
/// probed, cap at `EXT_PAR_SPILL_MIN` so unprobed inputs above `EXT_PAR_SPILL_MIN / 33` use exact
/// pre-counting instead of assuming the 512 MiB default ceiling.
#[inline]
pub(crate) fn ext_sort_work_cap(limits: RunLimits, probed: bool) -> u64 {
if probed {
limits.work
} else {
rdx_min(limits.work, EXT_PAR_SPILL_MIN)
}
}

pub(crate) fn ext_emit_chunk(data: &[u8], opts: &Options, workers: u64, work_cap: u64, sink: &mut OutSink) -> Result<(), SortFault> {
if data.len() as u64 > EXT_MAX_CHUNK {
// Only a single giant record may exceed the byte window. It is
// already terminated and sorted. Never narrow its length to u32.
io_sink_write(sink, data)?;
return Ok(());
}
let run = rdx_sort(data, opts, workers, work_cap);
eng_emit_sorted(data, &run, opts, sink)
}

pub(crate) fn ext_write_run(data: &[u8], opts: &Options, workers: u64, work_cap: u64, temps: &mut TempSet, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
sig_check(watch)?;
let (_, mut out) = ext_temp(opts, temps)?;
{
let mut out_scope__ = Scoped::new(out, io_sink_close_quiet);
{
let out = &mut *out_scope__;
ext_emit_chunk(data, opts, workers, work_cap, out)?;
}
out = out_scope__.release();
}
io_sink_finish(out)?;
sig_check(watch)?;
ext_compact(opts, temps, watch)
}

/// Keep only a bounded tail of paths for very long streams. Once the
/// ordinary queue is full, carry adjacent equal-height groups like digits
/// in base `batch`. A run is copied at most once per level and cannot
/// overtake an older run with the same key.
pub(crate) fn ext_compact(opts: &Options, temps: &mut TempSet, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
let batch = opts.batch_size;
let mut height: u64 = 0;
temps.levels.push(height);
if temps.names.len() < 256 {
return Ok(());
}
while temps.names.len() as u64 >= batch {
let n = temps.names.len() as u64;
let start = n - batch;
for i in start..n {
if temps.levels[i as usize] != height {
return Ok(());
}
}
sig_check(watch)?;
let (path, mut out) = ext_temp(opts, temps)?;
{
let mut out_scope__ = Scoped::new(out, io_sink_close_quiet);
{
let out = &mut *out_scope__;
ext_merge_paths(&(&temps.names)[start as usize..n as usize], opts, out, watch)?;
}
out = out_scope__.release();
}
io_sink_finish(out)?;
for i in start..n {
match rt::sys::fs::remove_os(&temps.names[i as usize]) { Ok(()) => {}, Err(IoError { kind, path }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot remove: ", &path, &": ", &kind]))), };
}
temps.names.truncate(start as usize);
temps.names.push(path);
temps.levels.truncate(start as usize);
height += 1;
temps.levels.push(height);
}
Ok(())
}

/// Reduce only enough inputs to fit the final batch. With 17 runs and a
/// fan-in of 16, merge the first two once, not all 17 twice. All batches
/// consume contiguous inputs, preserving original order across equal keys.
/// Only the prefix `owned` contains our own temporaries; `-m` files never do.
pub(crate) fn ext_merge_queue(queue: Vec<OsPath>, opts: &Options, temps: &mut TempSet, sink: &mut OutSink, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
let batch = opts.batch_size;
let mut list = queue;
let mut owned: u64 = if opts.merge {
0
} else {
list.len() as u64
};
while list.len() as u64 > batch {
let total = list.len() as u64;
let mut next: Vec<OsPath> = Vec::with_capacity(total as usize);
let prev_owned = owned;
owned = 0;
{
let paths = &list[..];
let mut at: u64 = 0;
while at + 1 < total && next.len() as u64 + total - at > batch {
sig_check(watch)?;
let need = next.len() as u64 + total - at - batch;
let take = rdx_min(total - at, rdx_min(batch, need + 1));
let (path, mut out) = ext_temp(opts, temps)?;
{
let mut out_scope__ = Scoped::new(out, io_sink_close_quiet);
{
let out = &mut *out_scope__;
ext_merge_paths(&paths[at as usize..(at + take) as usize], opts, out, watch)?;
}
out = out_scope__.release();
}
io_sink_finish(out)?;
next.push(path);
owned += 1;
for i in at..at + take {
if i < prev_owned {
let _ = match 'try_24: {
match rt::sys::fs::remove_os(&paths[i as usize]) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}
}
at += take;
}
while at < total {
if at < prev_owned {
owned += 1;
}
next.push(paths[at as usize].clone());
at += 1;
}
}
list = next;
}
sig_check(watch)?;
ext_merge_paths(&list, opts, sink, watch)
}

pub(crate) fn ext_merge_files(opts: &Options, sink: &mut OutSink, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
let mut temps = ext_temp_set(opts);
let end_26__ = {
let queue: Vec<OsPath> = if opts.files.is_empty() {
vec![rt::OsPath::from_str("-")]
} else {
rt::clone_vec(&opts.files)
};
ext_merge_queue(queue, opts, &mut temps, sink, watch)
};
ext_remove_files(&temps);
end_26__
}

/// Small spills below 8 MiB do not amortize pool dispatch or worker-local caches.
pub(crate) const EXT_PAR_SPILL_MIN: u64 = 8_388_608;

/// `work` accounts for both source bytes and the two compact `LineRec` planes (32 B/line;
/// `rdx_transpose_balance` drops the source stripe before re-transposing so peak index storage
/// stays within two planes at every worker count). This also determines when `-T` is needed.
/// `ext_limits` always maintains `per_line + 1 <= work <= EXT_MAX_CHUNK < std.u32.MAX`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RunLimits {
pub(crate) work: u64,
pub(crate) per_line: u64,
pub(crate) delim: u8,
}

/// Computes the run byte budget and per-line charge capped by `min(max_chunk, EXT_MAX_CHUNK)`.
/// Independent of worker count, so small inputs with explicit `-S` also defer `Tasks.width()`.
pub(crate) fn ext_limits(opts: &Options, max_chunk: u64) -> RunLimits {
let per_line = 2 * std::mem::size_of::<LineRec>() as u64;
let cap = (per_line + 1).max(rdx_min(max_chunk, EXT_MAX_CHUNK));
let mut work = cap;
if opts.buffer_size != 0 {
// Round to the next 32-byte boundary and reserve room to discover EOF.
// A too-small buffer must still hold at least one record.
let request = rdx_min(opts.buffer_size, cap);
let floor_cap = cap + per_line + 2;
let floor = if opts.batch_size > floor_cap / 34 {
floor_cap
} else {
34 * opts.batch_size
};
let bytes = if request < floor {
floor
} else {
request
};
let aligned = bytes + 32 - bytes % 32;
if aligned <= 2 * per_line + 2 {
work = per_line + 1;
} else {
work = rdx_min(aligned - per_line - 2, cap);
}
}
RunLimits { work, per_line, delim: types_delim(opts) }
}

/// Resolves the worker count for a `data_len`-byte run or mapped scan under `limits`.
pub(crate) fn ext_run_workers(opts: &Options, limits: RunLimits, data_len: u64) -> u64 {
if limits.work < EXT_PAR_SPILL_MIN {
return 1;
}
eng_sort_workers(opts, data_len)
}

#[derive(Debug)]
pub(crate) struct RunWindow {
pub(crate) buf: Bytes,
pub(crate) used: u64,
}

/// Fit as many bytes of src as possible into `left`. A whole SIMD
/// block usually fits; only the block at a run boundary needs a walk.
pub(crate) fn ext_fit(src: &[u8], left: u64, limits: RunLimits) -> (u64, u64) {
let mut at: u64 = 0;
let mut cost: u64 = 0;
while (src.len() as u64).wrapping_sub(at) >= 64 {
let lines = rt::bytes::mask64(src, at, limits.delim).count_ones() as u64;
let next = cost.wrapping_add(64).wrapping_add(lines.wrapping_mul(limits.per_line));
if next > left {
break;
}
cost = next;
at = at.wrapping_add(64);
}
while at < src.len() as u64 {
let next = cost.wrapping_add(1).wrapping_add((if src[at as usize] == limits.delim {
limits.per_line
} else {
0
}));
if next > left {
break;
}
cost = next;
at = at.wrapping_add(1);
}
(at, cost)
}

/// Only complete records are eligible to spill. If the entire window
/// holds one unfinished record, scan only new bytes until its terminator;
/// never repeatedly rescan a long line, and release its excess capacity.
pub(crate) fn ext_feed(src: &[u8], opts: &Options, limits: RunLimits, chunk: &mut RunWindow, temps: &mut TempSet, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
let mut at: u64 = 0;
while at < src.len() as u64 {
if chunk.used < limits.work {
let (take, cost) = ext_fit(&src[at as usize..src.len()], limits.work - chunk.used, limits);
rt::push_bytes(&mut chunk.buf, &src[at as usize..(at + take) as usize]);
chunk.used += cost;
at += take;
if at == src.len() as u64 {
return Ok(());
}
}
if chunk.used > chunk.buf.len() as u64 {
// A nonzero line charge proves at least one delimiter exists.
let mut cut = chunk.buf.len() as u64;
while chunk.buf[(cut - 1) as usize] != limits.delim {
cut -= 1;
}
let workers = ext_run_workers(opts, limits, cut);
ext_write_run(&chunk.buf[..cut as usize], opts, workers, limits.work, temps, watch)?;
chunk.buf.drain(..cut as usize);
if chunk.buf.is_empty() && chunk.buf.capacity() as u64 > limits.work * 2 {
chunk.buf = Bytes::with_capacity(rdx_min(limits.work, EXT_WINDOW) as usize);
}
chunk.used = chunk.buf.len() as u64;
} else {
let hit = rt::bytes::find_byte(src, at, src.len() as u64, limits.delim);
if hit == src.len() as u64 {
rt::push_bytes(&mut chunk.buf, &src[at as usize..hit as usize]);
chunk.used = chunk.buf.len() as u64;
return Ok(());
}
rt::push_bytes(&mut chunk.buf, &src[at as usize..(hit + 1) as usize]);
chunk.used = chunk.buf.len() as u64 + limits.per_line;
at = hit + 1;
}
}
Ok(())
}

/// File boundaries terminate a pending record independently of the next
/// input. Read into a separate fixed-size buffer: `Fs.read_some` can fill
/// *all* spare capacity, even in a buffer grown for a previous long line.
/// The buffer is owned by the caller so every input file reuses one allocation.
pub(crate) fn ext_stream_file(src: ExtIn, opts: &Options, limits: &mut RunLimits, probed: &mut bool, chunk: &mut RunWindow, temps: &mut TempSet, watch: &Option<SignalWatcher>, read_buf: &mut Bytes) -> Result<(), SortFault> {
let mut src_scope = Scoped::new(src, ext_close_input);
let src = &mut *src_scope;
let mut terminated = true;
loop {
sig_check(watch)?;
read_buf.clear();
let got = ext_read_input(src, read_buf)?;
if got == 0 {
break;
}
terminated = read_buf[(got - 1) as usize] == limits.delim;
let worst_add = got.saturating_add(1).saturating_mul(limits.per_line + 1);
if !*probed && chunk.used.saturating_add(worst_add) > EXT_PAR_SPILL_MIN {
*limits = ext_limits(opts, ext_buf_chunk_cap(main_probe_chunk_cap(opts)));
*probed = true;
}
ext_feed(read_buf, opts, *limits, chunk, temps, watch)?;
}
if !terminated {
let tail: [u8; 1] = [limits.delim];
ext_feed(&tail, opts, *limits, chunk, temps, watch)?;
};
Ok(())
}

/// Finish a single run directly. Otherwise release the byte window before
/// opening the tournament's input readers. When `cap_hint` is `.None`, host
/// memory is probed lazily before a run's worst-case charged work exceeds
/// `EXT_PAR_SPILL_MIN` so short streams skip `/proc/meminfo` and `sysctl`.
pub(crate) fn ext_sort_external(opts: &Options, cap_hint: Option<u64>, sink: &mut OutSink, watch: &Option<SignalWatcher>) -> Result<(), SortFault> {
sig_check(watch)?;
let mut limits = ext_limits(opts, ext_buf_chunk_cap(cap_hint.unwrap_or(EXT_BASE_CHUNK)));
let mut probed = matches!(cap_hint, Some(_)) || limits.work <= EXT_PAR_SPILL_MIN;
let mut temps = ext_temp_set(opts);
let end_32__ = 'defer_32: {
{
let initial = if limits.work <= EXT_PAR_SPILL_MIN {
limits.work
} else {
EXT_WINDOW
};
let mut chunk = RunWindow { buf: Bytes::with_capacity(initial as usize), used: 0 };
let count: u64 = if opts.files.is_empty() {
1
} else {
opts.files.len() as u64
};
let mut read_buf: Bytes = Bytes::with_capacity(EXT_WINDOW as usize);
for i in 0..count {
let src: ExtIn = if opts.files.is_empty() {
match ext_open_input(&rt::OsPath::from_str("-")) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) }
} else {
match ext_open_input(&opts.files[i as usize]) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) }
};
match ext_stream_file(src, opts, &mut limits, &mut probed, &mut chunk, &mut temps, watch, &mut read_buf) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) };
}
match sig_check(watch) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) };
if !chunk.buf.is_empty() {
let data = &chunk.buf[..];
let workers = ext_run_workers(opts, limits, data.len() as u64);
let work_cap = ext_sort_work_cap(limits, probed);
if temps.names.is_empty() {
match ext_emit_chunk(data, opts, workers, work_cap, sink) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) };
break 'defer_32 Ok(());
}
match ext_write_run(data, opts, workers, work_cap, &mut temps, watch) { Ok(v) => v, Err(e) => break 'defer_32 Err(e) };
}
}
let queue = rt::clone_vec(&temps.names);
ext_merge_queue(queue, opts, &mut temps, sink, watch)
};
ext_remove_files(&temps);
end_32__
}
