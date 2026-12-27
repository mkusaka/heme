//! `apps/bawk2/streams.blood`.
use crate::*;

pub const OUT_BUF_CAP: u64 = 262_144;

pub(crate) const ST_MAX_OPEN_OUT_FDS: u64 = 128;

pub(crate) const ST_FILE_INIT_CAP: u64 = 4_096;

/// Output buffer tagged with the originating reader's `(id, buf_gen)` so borrowed contiguous
/// runs can never outlive a reader refill or compaction.
#[derive(Debug)]
pub struct OutBuf {
pub buf: Bytes,
pub pending_reader_id: u32,
pub pending_buf_gen: u64,
pub pending_lo: u64,
pub pending_len: u64,
pub epipe_hit: bool,
pub io_err_hit: bool,
pub(crate) slab: Vec<u8>,
pub slab_len: u64,
}

impl OutBuf {
pub fn new() -> OutBuf {
OutBuf { buf: Bytes::new(), pending_reader_id: 0, pending_buf_gen: 0, pending_lo: 0, pending_len: 0, epipe_hit: false, io_err_hit: false, slab: Vec::new(), slab_len: 0 }
}
}

impl OutBuf {
/// Moves staged short-write bytes from `ob.slab` into `ob.buf` to preserve FIFO ordering.
#[cold]
pub fn drain_slab(&mut self) {
if self.slab_len > 0 {
rt::push_bytes(&mut self.buf, &self.slab[..self.slab_len as usize]);
self.slab_len = 0;
}
}
}

impl OutBuf {
/// Ensures `ob.slab` can hold at least `OUT_BUF_CAP + 4096` bytes (starting small at 256 B
/// for tiny inputs so short invocations avoid allocating or zeroing 260 KiB).
#[cold]
pub fn grow_slab(&mut self, min_need: u64) {
let cur: u64 = self.slab.len() as u64;
let target: u64 = if cur == 0 && min_need <= 192 {
256
} else {
let want: u64 = min_need + 64;
if want > OUT_BUF_CAP + 4_096 {
want
} else {
OUT_BUF_CAP + 4_096
}
};
if cur < target {
let _ = buf_reserve(&mut self.slab, target - cur);
let mut i: u64 = cur;
while i < target {
let _ = self.slab.push(0);
i += 1;
}
}
}
}

#[inline(always)]
pub(crate) fn slab_copy_up_to_32(dst: &mut [u8], wp: u64, src: &[u8], off: u64, len: u64) {
if len == 0 {
return;
}
if (src.len() as u64).wrapping_sub(off) >= 32 {
U8x32::load(src, off as usize).store(dst, wp as usize);
return;
}
if len >= 16 {
let tail: u64 = len.wrapping_sub(16);
U8x16::load(src, off as usize).store(dst, wp as usize);
U8x16::load(src, off.wrapping_add(tail) as usize).store(dst, wp.wrapping_add(tail) as usize);
} else if len >= 8 {
let tail: u64 = len.wrapping_sub(8);
store_u64_le(dst, wp, load_u64_le(src, off));
store_u64_le(dst, wp.wrapping_add(tail), load_u64_le(src, off.wrapping_add(tail)));
} else if len >= 4 {
let tail: u64 = len.wrapping_sub(4);
store_u32_le(dst, wp, load_u32_le(src, off));
store_u32_le(dst, wp.wrapping_add(tail), load_u32_le(src, off.wrapping_add(tail)));
} else {
let mid: u64 = len >> 1;
let last: u64 = len.wrapping_sub(1);
dst[wp as usize] = src[off as usize];
dst[wp.wrapping_add(mid) as usize] = src[off.wrapping_add(mid) as usize];
dst[wp.wrapping_add(last) as usize] = src[off.wrapping_add(last) as usize];
}
}

impl OutBuf {
/// Fast-path appends `src[off..off+len]` plus `sep` directly into `ob.slab` using one `u8x32`
/// store when `len <= 32` and the slab has >= 64 bytes of slack. Returns `false` on fallback.
#[inline(always)]
pub fn try_slab_1(&mut self, src: &[u8], off: u64, len: u64, sep: u8) -> bool {
let wp: u64 = self.slab_len;
let slen: u64 = self.slab.len() as u64;
if len > 32 || slen < 64 || wp > slen.wrapping_sub(64) {
return false;
}
if off > src.len() as u64 || len > (src.len() as u64).wrapping_sub(off) {
return false;
}
let dst = &mut self.slab[..slen as usize];
slab_copy_up_to_32(dst, wp, src, off, len);
dst[wp.wrapping_add(len) as usize] = sep;
self.slab_len = wp.wrapping_add(len).wrapping_add(1);
true
}
}

impl OutBuf {
/// Fast-path appends `src[o0..o0+l0]`, `ofs`, `src[o1..o1+l1]`, `ors` into `ob.slab` when both
/// fields are `<= 32` bytes and the slab has >= 96 bytes of slack.
#[inline(always)]
pub fn try_slab_2(&mut self, src: &[u8], o0: u64, l0: u64, ofs: u8, o1: u64, l1: u64, ors: u8) -> bool {
let wp: u64 = self.slab_len;
let slen: u64 = self.slab.len() as u64;
if l0 > 32 || l1 > 32 || slen < 96 || wp > slen.wrapping_sub(96) {
return false;
}
if o0 > src.len() as u64 || l0 > (src.len() as u64).wrapping_sub(o0) || o1 > src.len() as u64 || l1 > (src.len() as u64).wrapping_sub(o1) {
return false;
}
let dst = &mut self.slab[..slen as usize];
slab_copy_up_to_32(dst, wp, src, o0, l0);
let p1: u64 = wp.wrapping_add(l0);
dst[p1 as usize] = ofs;
let p2: u64 = p1.wrapping_add(1);
slab_copy_up_to_32(dst, p2, src, o1, l1);
dst[p2.wrapping_add(l1) as usize] = ors;
self.slab_len = p2.wrapping_add(l1).wrapping_add(1);
true
}
}

impl OutBuf {
/// Fast-path appends 3 short slices (`<= 32` bytes each) separated by `ofs` and terminated by `ors`.
#[inline(always)]
pub fn try_slab_3_slices(&mut self, s0: &[u8], s1: &[u8], s2: &[u8], ofs: u8, ors: u8) -> bool {
let wp: u64 = self.slab_len;
let slen: u64 = self.slab.len() as u64;
if s0.len() > 32 || s1.len() > 32 || s2.len() > 32 || slen < 128 || wp > slen.wrapping_sub(128) {
return false;
}
let dst = &mut self.slab[..slen as usize];
slab_copy_up_to_32(dst, wp, s0, 0, s0.len() as u64);
let p1: u64 = wp.wrapping_add(s0.len() as u64);
dst[p1 as usize] = ofs;
slab_copy_up_to_32(dst, p1.wrapping_add(1), s1, 0, s1.len() as u64);
let p2: u64 = p1.wrapping_add(1).wrapping_add(s1.len() as u64);
dst[p2 as usize] = ofs;
slab_copy_up_to_32(dst, p2.wrapping_add(1), s2, 0, s2.len() as u64);
let p3: u64 = p2.wrapping_add(1).wrapping_add(s2.len() as u64);
dst[p3 as usize] = ors;
self.slab_len = p3.wrapping_add(1);
true
}
}

impl OutBuf {
/// Materializes any pending contiguous borrowed slice from `reader_buf` into `ob.buf`.
pub fn flush_pending_borrow(&mut self, reader_buf: &[u8]) {
if self.pending_len > 0 {
if self.slab_len > 0 {
self.drain_slab();
}
let hi: u64 = self.pending_lo + self.pending_len;
if hi <= reader_buf.len() as u64 {
rt::push_bytes(&mut self.buf, &reader_buf[self.pending_lo as usize..hi as usize]);
}
self.pending_lo = 0;
self.pending_len = 0;
}
}
}

#[derive(Debug)]
pub struct OutFileEntry {
pub active: bool,
pub path: Bytes,
pub fd: Option<Fd>,
pub buf: Bytes,
pub(crate) ever_written: bool,
pub(crate) is_null: bool,
pub(crate) append: bool,
pub(crate) is_regular: bool,
}

impl OutFileEntry {
pub(crate) fn mk(path: Bytes, fd: Option<Fd>, buf: Bytes, is_null: bool, append: bool, is_regular: bool) -> OutFileEntry {
OutFileEntry { active: true, path, fd, buf, ever_written: true, is_null, append, is_regular }
}
}

pub(crate) fn st_fd_is_regular(fd: Fd) -> bool {
match 'try_2: {
Ok(matches!((match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }).kind, FileKind::File))
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PipeFlush {
Ok,
Broken,
Err,
}

#[derive(Debug)]
pub struct OutPipeEntry {
pub active: bool,
pub cmd: Bytes,
pub child: Option<PipeChild>,
pub buf: Bytes,
pub broken: bool,
}

#[derive(Debug)]
pub struct InStreamEntry {
pub active: bool,
pub key: Bytes,
pub is_pipe: bool,
pub reader: InputReader,
}

#[derive(Debug)]
pub struct StreamTable {
pub safe_mode: bool,
pub posix_mode: bool,
pub sigpipe_ignored_by_us: bool,
pub(crate) sigpipe_guard: Option<SigpipeGuard>,
pub stdout: OutBuf,
pub out_files: Vec<OutFileEntry>,
pub free_out_files: Vec<u64>,
pub(crate) out_file_idx: Map<Str, u64>,
pub open_out_fd_count: u64,
pub out_pipes: Vec<OutPipeEntry>,
pub free_out_pipes: Vec<u64>,
pub in_streams: Vec<InStreamEntry>,
pub free_in_streams: Vec<u64>,
pub(crate) next_reader_id: u32,
pub(crate) last_in_idx: u64,
}

impl StreamTable {
pub fn new(safe_mode: bool, posix_mode: bool) -> StreamTable {
StreamTable { safe_mode, posix_mode, sigpipe_ignored_by_us: false, sigpipe_guard: None, stdout: OutBuf::new(), out_files: Vec::new(), free_out_files: Vec::new(), open_out_fd_count: 0, out_pipes: Vec::new(), free_out_pipes: Vec::new(), in_streams: Vec::new(), free_in_streams: Vec::new(), out_file_idx: rt::Map::<Str, u64>::new(), next_reader_id: 1, last_in_idx: u64::MAX }
}
}

pub(crate) fn st_bytes_copy(src: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(src.len());
if !src.is_empty() {
rt::push_bytes(&mut b, src);
}
b
}

pub(crate) fn st_eq_ascii_ci(a: &[u8], b: &str) -> bool {
if a.len() != b.len() {
return false;
}
for i in 0..a.len() as u64 {
let ca: u8 = if a[i as usize] >= b'A' && a[i as usize] <= b'Z' {
a[i as usize] + 32
} else {
a[i as usize]
};
let cb: u8 = b.as_bytes()[i as usize];
if ca != cb {
return false;
}
}
true
}

pub(crate) fn st_is_win_null(path: &[u8]) -> bool {
{
false
}
}

pub(crate) fn st_drop_fd(fd_opt: Option<Fd>) {
match fd_opt {
Some(f) => rt::sys::fs::close_quiet(f),
None => {},
}
}

pub(crate) fn st_drop_pipe_child(child_opt: Option<PipeChild>) {
match child_opt {
Some(c) => {
let _ = rt::PipeChild::close_exit(c).ok();
},
None => {},
}
}

pub(crate) fn st_drop_sigpipe_guard(guard_opt: Option<SigpipeGuard>) {
match guard_opt {
Some(g) => rt::SigpipeGuard::restore(g),
None => {},
}
}

/// Lazily installs a scoped, refcounted `SIGPIPE` ignore guard on the first output pipe write so
/// a filter exiting early yields `BrokenPipe` instead of killing the process. Records whether *this*
/// guard replaced a non-`SIG_IGN` disposition so spawned children restore `SIG_DFL` (preserving
/// caller-inherited `SIG_IGN`).
pub(crate) fn st_ensure_sigpipe_ignored(st: &mut StreamTable) {
if matches!(st.sigpipe_guard, Some(_)) {
return;
}
let g_opt: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
match g_opt {
Some(g) => {
st.sigpipe_ignored_by_us = rt::SigpipeGuard::owned(&g);
let old: Option<SigpipeGuard> = std::mem::replace(&mut st.sigpipe_guard, Some(g));
st_drop_sigpipe_guard(old);
},
None => {},
}
}

pub(crate) fn st_handle_stdout_write_res(st: &mut StreamTable, write_res: &Result<(), IoError>) -> Result<(), RuntimeError> {
if let Err(err) = write_res {
if err.kind == IoKind::BrokenPipe {
st.stdout.epipe_hit = true;
return Ok(());
}
st.stdout.io_err_hit = true;
return Err(RuntimeError { msg: Str::lit("error writing standard output"), safe: false });
};
Ok(())
}

#[inline(always)]
pub(crate) fn st_flush_pending_or_slab(st: &mut StreamTable, reader_buf: &[u8]) {
if st.stdout.pending_len > 0 {
st.stdout.flush_pending_borrow(reader_buf);
} else if st.stdout.slab_len > 0 {
st.stdout.drain_slab();
}
}

pub(crate) fn st_flush_stdout_ok(st: &mut StreamTable, reader_buf: &[u8]) -> bool {
st.stdout.flush_pending_borrow(reader_buf);
match 'try_4: {
match st.flush_stdout() { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(!st.stdout.epipe_hit)
} { Ok(v) => v, Err(RuntimeError { .. }) => false, }
}

pub(crate) fn st_shell_spawn_opts(st: &StreamTable, stdin: StdinMode) -> SpawnOptions {
SpawnOptions { stdin, stdout: Stream::Inherit, stderr: Stream::Inherit, own_group: false, reset_sigpipe: st.sigpipe_ignored_by_us, detached: false }
}

pub(crate) fn st_write_raw_stdout(st: &mut StreamTable, data: &[u8]) -> Result<(), RuntimeError> {
if data.is_empty() || st.stdout.epipe_hit {
return Ok(());
}
let write_res: Result<(), IoError> = match 'try_5: {
match rt::sys::stdio::write_out(data) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e), };
st_handle_stdout_write_res(st, &write_res)
}

impl StreamTable {
/// Flushes buffered stdout bytes via `std.sys.Stdio.write_out`.
pub fn flush_stdout(&mut self) -> Result<(), RuntimeError> {
if self.stdout.buf.is_empty() && self.stdout.slab_len == 0 {
return Ok(());
}
if self.stdout.epipe_hit {
self.stdout.buf.clear();
self.stdout.slab_len = 0;
return Ok(());
}
let write_res: Result<(), IoError> = match 'try_6: {
if !self.stdout.buf.is_empty() {
match rt::sys::stdio::write_out(&self.stdout.buf) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
}
if self.stdout.slab_len > 0 {
match rt::sys::stdio::write_out(&self.stdout.slab[..self.stdout.slab_len as usize]) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
}
Ok(Ok(()))
} { Ok(v) => v, Err(e) => Err(e), };
self.stdout.buf.clear();
self.stdout.slab_len = 0;
st_handle_stdout_write_res(self, &write_res)
}
}

impl StreamTable {
/// Appends bytes to stdout (flushing any pending borrow first, and flushing at `OUT_BUF_CAP`).
pub fn write_stdout_bytes(&mut self, bytes: &[u8], reader_buf: &[u8]) -> Result<(), RuntimeError> {
if bytes.is_empty() || self.stdout.epipe_hit {
return Ok(());
}
st_flush_pending_or_slab(self, reader_buf);
if bytes.len() as u64 >= OUT_BUF_CAP {
self.flush_stdout()?;
st_write_raw_stdout(self, bytes)?;
return Ok(());
}
if self.stdout.buf.len() as u64 + bytes.len() as u64 >= OUT_BUF_CAP {
self.flush_stdout()?;
if self.stdout.epipe_hit {
return Ok(());
}
}
if self.stdout.buf.capacity() == 0 && bytes.len() <= 256 {
bytes_reserve(&mut self.stdout.buf, 256);
}
rt::push_bytes(&mut self.stdout.buf, bytes);
Ok(())
}
}

impl StreamTable {
/// Queues a contiguous slice borrowed from `reader_buf`, coalescing adjacent hits from the same
/// `(reader_id, buf_gen)` generation and flushing before `OUT_BUF_CAP`.
pub fn queue_borrowed_stdout(&mut self, reader_id: u32, buf_gen: u64, lo: u64, len: u64, reader_buf: &[u8]) -> Result<(), RuntimeError> {
if len == 0 || self.stdout.epipe_hit {
return Ok(());
}
if self.stdout.pending_len > 0 && self.stdout.pending_reader_id == reader_id && self.stdout.pending_buf_gen == buf_gen && self.stdout.pending_lo + self.stdout.pending_len == lo && self.stdout.buf.len() as u64 + self.stdout.pending_len + len < OUT_BUF_CAP {
self.stdout.pending_len += len;
return Ok(());
}
st_flush_pending_or_slab(self, reader_buf);
if self.stdout.buf.len() as u64 + len >= OUT_BUF_CAP {
if !self.stdout.buf.is_empty() {
self.flush_stdout()?;
if self.stdout.epipe_hit {
return Ok(());
}
}
if len >= OUT_BUF_CAP {
st_write_raw_stdout(self, &reader_buf[lo as usize..(lo + len) as usize])?;
return Ok(());
}
}
self.stdout.pending_reader_id = reader_id;
self.stdout.pending_buf_gen = buf_gen;
self.stdout.pending_lo = lo;
self.stdout.pending_len = len;
Ok(())
}
}

pub(crate) fn st_write_stderr(data: &[u8]) {
if data.is_empty() {
return;
}
let _ = rt::sys::stdio::write_err_bytes(data).ok();
}

pub(crate) fn st_find_out_file(st: &StreamTable, path: &[u8]) -> Option<u64> {
if let Ok(s) = bytes_to_str(path) {
if let Some(i) = st.out_file_idx.lookup_str(&s) {
if i < st.out_files.len() as u64 && st.out_files[i as usize].active && rt::bytes::eq(&st.out_files[i as usize].path, path) {
return Some(i);
}
}
return None;
}
for i in 0..st.out_files.len() as u64 {
if st.out_files[i as usize].active && rt::bytes::eq(&st.out_files[i as usize].path, path) {
return Some(i);
}
}
None
}

pub(crate) fn st_find_out_pipe(st: &StreamTable, cmd: &[u8]) -> Option<u64> {
for i in 0..st.out_pipes.len() as u64 {
if st.out_pipes[i as usize].active && rt::bytes::eq(&st.out_pipes[i as usize].cmd, cmd) {
return Some(i);
}
}
None
}

pub(crate) fn st_find_in_stream(st: &StreamTable, key: &[u8], is_pipe: bool) -> Option<u64> {
for i in 0..st.in_streams.len() as u64 {
if st.in_streams[i as usize].active && st.in_streams[i as usize].is_pipe == is_pipe && rt::bytes::eq(&st.in_streams[i as usize].key, key) {
return Some(i);
}
}
None
}

pub(crate) fn st_write_file_err(st: &StreamTable, idx: u64) -> RuntimeError {
let shown: Str = rt::OsPath::from_bytes(&st.out_files[idx as usize].path).display_safe();
RuntimeError { msg: rt::text(&[&"error writing file ", &shown]), safe: false }
}

/// Flushes `out_files[idx]`, returning the first slot index whose flush failed (either a
/// recycled victim evicted to reopen `idx`, or `idx` itself) or `.None` on success.
pub(crate) fn st_flush_out_file_idx(st: &mut StreamTable, idx: u64, allow_recycle: bool) -> Option<u64> {
if !st.out_files[idx as usize].active || st.out_files[idx as usize].is_null {
return None;
}
if st.out_files[idx as usize].buf.is_empty() && st.out_files[idx as usize].ever_written {
return None;
}
let fd_opt: Option<Fd> = std::mem::replace(&mut st.out_files[idx as usize].fd, None);
let mut opened_new: bool = false;
let mut opened_reg: bool = false;
let mut failed: Option<u64> = None;
let fd_res: Option<Fd> = match fd_opt {
Some(f) => Some(f),
None => {
if allow_recycle && st.open_out_fd_count >= ST_MAX_OPEN_OUT_FDS {
failed = st_recycle_oldest_out_fd(st, idx);
}
let how: OpenHow = if st.out_files[idx as usize].ever_written || st.out_files[idx as usize].append {
OpenHow::Append
} else {
OpenHow::Truncate
};
let osp: OsPath = rt::OsPath::from_bytes(&st.out_files[idx as usize].path);
match 'try_10: {
let f: Fd = match rt::sys::fs::open_os(&osp, how) { Ok(v) => v, Err(e) => break 'try_10 Err(e) };
opened_reg = st_fd_is_regular(f);
opened_new = true;
Ok(Some(f))
} { Ok(v) => v, Err(IoError { .. }) => {
st.stdout.io_err_hit = true;
st.out_files[idx as usize].buf.clear();
None
}, }
},
};
if opened_new {
st.out_files[idx as usize].is_regular = opened_reg;
if opened_reg {
st.open_out_fd_count += 1;
}
}
let put_back: Option<Fd> = match fd_res {
None => {
if matches!(failed, None) {
failed = Some(idx);
}
None
},
Some(f) => {
if !st.out_files[idx as usize].buf.is_empty() {
let w_ok: bool = match 'try_11: {
match rt::sys::fs::write_all(f, &st.out_files[idx as usize].buf) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => {
st.stdout.io_err_hit = true;
false
}, };
if !w_ok {
if matches!(failed, None) {
failed = Some(idx);
}
}
st.out_files[idx as usize].buf.clear();
}
st.out_files[idx as usize].ever_written = true;
Some(f)
},
};
let prev: Option<Fd> = std::mem::replace(&mut st.out_files[idx as usize].fd, put_back);
st_drop_fd(prev);
failed
}

pub(crate) fn st_recycle_oldest_out_fd(st: &mut StreamTable, skip_idx: u64) -> Option<u64> {
for i in 0..st.out_files.len() as u64 {
if i == skip_idx || !st.out_files[i as usize].active || !st.out_files[i as usize].is_regular {
continue;
}
if matches!(st.out_files[i as usize].fd, Some(_)) {
let failed: Option<u64> = st_flush_out_file_idx(st, i, false);
let old: Option<Fd> = std::mem::replace(&mut st.out_files[i as usize].fd, None);
let had_fd: bool = matches!(old, Some(_));
st_drop_fd(old);
if had_fd && st.open_out_fd_count > 0 {
st.open_out_fd_count -= 1;
}
return failed;
}
}
None
}

pub(crate) fn st_alloc_out_file_slot(st: &mut StreamTable, entry: OutFileEntry) -> u64 {
let utf8_key: Option<Str> = if entry.active {
match bytes_to_str(&entry.path) {
Ok(s) => Some(s.clone()),
Err(_) => None,
}
} else {
None
};
let reused: Option<u64> = st.free_out_files.pop().ok_or(NotFound {}).ok();
let idx: u64 = match reused {
Some(i) => {
let old: OutFileEntry = std::mem::replace(&mut st.out_files[i as usize], entry);
if old.active {
if let Ok(os) = bytes_to_str(&old.path) {
let _ = st.out_file_idx.remove(&os);
}
}
close_out_file(old);
i
},
None => {
let i: u64 = st.out_files.len() as u64;
st.out_files.push(entry);
i
},
};
match utf8_key {
Some(k) => st.out_file_idx.insert(k, idx),
None => {},
}
idx
}

impl StreamTable {
/// Returns the cached `in_streams` index when `target` matches the most recently used input file.
#[inline]
pub fn find_cached_in_file(&self, target: &[u8]) -> Option<u64> {
let idx: u64 = self.last_in_idx;
if idx < self.in_streams.len() as u64 && self.in_streams[idx as usize].active && !self.in_streams[idx as usize].is_pipe && rt::bytes::eq(&self.in_streams[idx as usize].key, target) {
return Some(idx);
}
None
}
}

pub(crate) fn st_flush_out_pipe_idx(st: &mut StreamTable, idx: u64) -> PipeFlush {
if !st.out_pipes[idx as usize].active {
return PipeFlush::Ok;
}
if st.out_pipes[idx as usize].broken {
st.out_pipes[idx as usize].buf.clear();
return PipeFlush::Broken;
}
if st.out_pipes[idx as usize].buf.is_empty() {
return PipeFlush::Ok;
}
let child_opt: Option<PipeChild> = std::mem::replace(&mut st.out_pipes[idx as usize].child, None);
let mut res: PipeFlush = PipeFlush::Ok;
let put_back: Option<PipeChild> = match child_opt {
None => {
st.out_pipes[idx as usize].buf.clear();
None
},
Some(c) => {
let mut pc: PipeChild = c;
res = match 'try_13: {
match rt::PipeChild::write_all(&mut pc, &st.out_pipes[idx as usize].buf) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(PipeFlush::Ok)
} { Ok(v) => v, Err(IoError { kind, .. }) => {
if kind == IoKind::BrokenPipe {
st.out_pipes[idx as usize].broken = true;
PipeFlush::Broken
} else {
st.stdout.io_err_hit = true;
PipeFlush::Err
}
}, };
st.out_pipes[idx as usize].buf.clear();
Some(pc)
},
};
let prev: Option<PipeChild> = std::mem::replace(&mut st.out_pipes[idx as usize].child, put_back);
st_drop_pipe_child(prev);
res
}

pub(crate) fn st_alloc_out_pipe_slot(st: &mut StreamTable, entry: OutPipeEntry) -> u64 {
let reused: Option<u64> = st.free_out_pipes.pop().ok_or(NotFound {}).ok();
match reused {
Some(idx) => {
let old: OutPipeEntry = std::mem::replace(&mut st.out_pipes[idx as usize], entry);
close_out_pipe(old);
idx
},
None => {
let idx: u64 = st.out_pipes.len() as u64;
st.out_pipes.push(entry);
idx
},
}
}

pub(crate) fn st_alloc_in_stream_slot(st: &mut StreamTable, entry: InStreamEntry) -> u64 {
st.last_in_idx = u64::MAX;
let reused: Option<u64> = st.free_in_streams.pop().ok_or(NotFound {}).ok();
match reused {
Some(idx) => {
let old: InStreamEntry = std::mem::replace(&mut st.in_streams[idx as usize], entry);
close_in_stream(old);
idx
},
None => {
let idx: u64 = st.in_streams.len() as u64;
st.in_streams.push(entry);
idx
},
}
}

pub(crate) fn st_next_reader_id(st: &mut StreamTable) -> u32 {
let id: u32 = st.next_reader_id;
st.next_reader_id = if id == u32::MAX {
1
} else {
id + 1
};
id
}

impl StreamTable {
/// Flushes stdout and all open output files/pipes.
pub fn flush_all(&mut self, reader_buf: &[u8]) -> Result<(), RuntimeError> {
self.stdout.flush_pending_borrow(reader_buf);
self.flush_stdout()?;
for i in 0..self.out_files.len() as u64 {
if self.out_files[i as usize].active {
if let Some(bad_idx) = st_flush_out_file_idx(self, i, true) {
return Err(st_write_file_err(self, bad_idx));
}
}
}
for i in 0..self.out_pipes.len() as u64 {
if self.out_pipes[i as usize].active {
if matches!(st_flush_out_pipe_idx(self, i), PipeFlush::Err) {
let shown: Str = rt::OsPath::from_bytes(&self.out_pipes[i as usize].cmd).display_safe();
return Err(RuntimeError { msg: rt::text(&[&"error writing pipe ", &shown]), safe: false });
}
}
}
Ok(())
}
}

impl StreamTable {
/// Flushes a specific open output stream or all outputs when `!has_arg || target.len == 0`.
/// Returns `0` on success and `-1` if `target` is not open or flushing failed.
pub fn fflush_named(&mut self, has_arg: bool, target: &[u8], reader_buf: &[u8]) -> i32 {
if !has_arg || target.is_empty() {
let mut ok: bool = st_flush_stdout_ok(self, reader_buf);
for i in 0..self.out_files.len() as u64 {
if self.out_files[i as usize].active {
if matches!(st_flush_out_file_idx(self, i, true), Some(_)) {
ok = false;
}
}
}
for i in 0..self.out_pipes.len() as u64 {
if self.out_pipes[i as usize].active {
if !matches!(st_flush_out_pipe_idx(self, i), PipeFlush::Ok) {
ok = false;
}
}
}
return if ok {
0
} else {
-1
};
}
if !self.posix_mode && rt::bytes::eq(target, b"/dev/stdout") {
let ok: bool = st_flush_stdout_ok(self, reader_buf);
return if ok {
0
} else {
-1
};
}
if !self.posix_mode && rt::bytes::eq(target, b"/dev/stderr") {
return 0;
}
if let Some(idx) = st_find_out_file(self, target) {
return if matches!(st_flush_out_file_idx(self, idx, true), None) {
0
} else {
-1
};
}
if let Some(idx) = st_find_out_pipe(self, target) {
return if matches!(st_flush_out_pipe_idx(self, idx), PipeFlush::Ok) {
0
} else {
-1
};
}
-1
}
}

impl StreamTable {
/// Writes `bytes` to a redirected target (`Trunc`, `Append`, or `Pipe`).
pub fn write_redir(&mut self, kind: RedirKind, target: &[u8], bytes: &[u8]) -> Result<(), RuntimeError> {
if self.safe_mode {
return Err(RuntimeError { msg: Str::lit("output redirection is forbidden in safe mode"), safe: true });
}
if matches!(kind, RedirKind::None) {
st_write_raw_stdout(self, bytes)?;
return Ok(());
}
if target.is_empty() {
return Err(RuntimeError { msg: Str::lit("null file name in print or getline"), safe: false });
}
if matches!(kind, RedirKind::Pipe) {
let idx: u64 = match st_find_out_pipe(self, target) {
Some(i) => i,
None => {
// Flush buffered stdout before spawning a child that inherits stdout.
self.flush_stdout()?;
if self.stdout.epipe_hit {
return Ok(());
}
st_ensure_sigpipe_ignored(self);
let opts: SpawnOptions = st_shell_spawn_opts(self, StdinMode::Pipe);
let child: PipeChild = match 'try_18: {
let raw_cmd: RawCommand = match rt::sys::raw_shell_command_for(rt::path::host_flavor(), target) { Ok(v) => v, Err(e) => break 'try_18 Err(e) };
Ok(match rt::sys::spawn_stdin_raw(&raw_cmd, &opts) { Ok(v) => v, Err(e) => break 'try_18 Err(e) })
} { Ok(v) => v, Err(IoError { .. }) => {
let shown: Str = rt::OsPath::from_bytes(target).display_safe();
return Err(RuntimeError { msg: rt::text(&[&"can't open pipe ", &shown]), safe: false });
}, };
let ne: OutPipeEntry = OutPipeEntry { active: true, cmd: st_bytes_copy(target), child: Some(child), buf: Bytes::with_capacity(ST_FILE_INIT_CAP as usize), broken: false };
st_alloc_out_pipe_slot(self, ne)
},
};
if self.out_pipes[idx as usize].broken || bytes.is_empty() {
return Ok(());
}
rt::push_bytes(&mut self.out_pipes[idx as usize].buf, bytes);
if self.out_pipes[idx as usize].buf.len() as u64 >= OUT_BUF_CAP {
if matches!(st_flush_out_pipe_idx(self, idx), PipeFlush::Err) {
let shown: Str = rt::OsPath::from_bytes(target).display_safe();
return Err(RuntimeError { msg: rt::text(&[&"error writing pipe ", &shown]), safe: false });
}
}
return Ok(());
}
if !self.posix_mode {
if rt::bytes::eq(target, b"/dev/stdout") {
self.write_stdout_bytes(bytes, b"")?;
return Ok(());
}
if rt::bytes::eq(target, b"/dev/stderr") {
st_write_stderr(bytes);
return Ok(());
}
}
let append: bool = matches!(kind, RedirKind::Append);
let idx: u64 = match st_find_out_file(self, target) {
Some(i) => i,
None => {
if st_is_win_null(target) {
let ne: OutFileEntry = OutFileEntry::mk(st_bytes_copy(target), None, Bytes::new(), true, append, false);
st_alloc_out_file_slot(self, ne)
} else {
if self.open_out_fd_count >= ST_MAX_OPEN_OUT_FDS {
if let Some(bad_idx) = st_recycle_oldest_out_fd(self, u64::MAX) {
return Err(st_write_file_err(self, bad_idx));
}
}
let osp: OsPath = rt::OsPath::from_bytes(target);
let how: OpenHow = if append {
OpenHow::Append
} else {
OpenHow::Truncate
};
let f: Fd = match rt::sys::fs::open_os(&osp, how) { Ok(v) => v, Err(IoError { .. }) => {
let shown: Str = osp.display_safe();
return Err(RuntimeError { msg: rt::text(&[&"can't open file ", &shown]), safe: false });
}, };
let is_reg: bool = st_fd_is_regular(f);
if is_reg {
self.open_out_fd_count += 1;
}
let ne: OutFileEntry = OutFileEntry::mk(st_bytes_copy(target), Some(f), Bytes::with_capacity(ST_FILE_INIT_CAP as usize), false, append, is_reg);
st_alloc_out_file_slot(self, ne)
}
},
};
if self.out_files[idx as usize].is_null || bytes.is_empty() {
return Ok(());
}
rt::push_bytes(&mut self.out_files[idx as usize].buf, bytes);
if self.out_files[idx as usize].buf.len() as u64 >= OUT_BUF_CAP {
if let Some(bad_idx) = st_flush_out_file_idx(self, idx, true) {
return Err(st_write_file_err(self, bad_idx));
}
};
Ok(())
}
}

impl StreamTable {
/// Ensures an input file stream for `getline < target` is open, returning its `in_streams` index
/// or `.None` if opening failed (so `getline` yields `-1`).
pub fn ensure_in_file(&mut self, target: &[u8]) -> Result<Option<u64>, RuntimeError> {
if self.safe_mode {
return Err(RuntimeError { msg: Str::lit("redirected getline is forbidden in safe mode"), safe: true });
}
if target.is_empty() {
return Err(RuntimeError { msg: Str::lit("null file name in print or getline"), safe: false });
}
if let Some(i) = self.find_cached_in_file(target) {
return Ok(Some(i));
}
if let Some(i) = st_find_in_stream(self, target, false) {
self.last_in_idx = i;
return Ok(Some(i));
}
// Flush any matching open output file so `print > f; getline < f` sees written bytes.
if let Some(oi) = st_find_out_file(self, target) {
if let Some(bad_idx) = st_flush_out_file_idx(self, oi, true) {
return Err(st_write_file_err(self, bad_idx));
}
}
let rid: u32 = st_next_reader_id(self);
let r: InputReader = if rt::bytes::eq(target, b"-") || (!self.posix_mode && rt::bytes::eq(target, b"/dev/stdin")) {
InputReader::from_stdin(rid)
} else if st_is_win_null(target) {
InputReader::from_mem(rid, Bytes::new())
} else {
let osp: OsPath = rt::OsPath::from_bytes(target);
let fd_opt: Option<Fd> = rt::sys::fs::open_os(&osp, OpenHow::Read).ok();
match fd_opt {
None => return Ok(None),
Some(f) => {
let mut ir: InputReader = InputReader::closed(rid);
ir.reset_source(ReaderSource::File(f));
ir
},
}
};
let entry: InStreamEntry = InStreamEntry { active: true, key: st_bytes_copy(target), is_pipe: false, reader: r };
let idx: u64 = st_alloc_in_stream_slot(self, entry);
self.last_in_idx = idx;
Ok(Some(idx))
}
}

impl StreamTable {
/// Ensures a streaming input pipe for `target | getline` is open, returning its `in_streams`
/// index or `.None` if spawning failed (so `getline` yields `-1`).
pub fn ensure_in_pipe(&mut self, target: &[u8], reader_buf: &[u8]) -> Result<Option<u64>, RuntimeError> {
if self.safe_mode {
return Err(RuntimeError { msg: Str::lit("pipe redirection is forbidden in safe mode"), safe: true });
}
if target.is_empty() {
return Err(RuntimeError { msg: Str::lit("null file name in print or getline"), safe: false });
}
if let Some(i) = st_find_in_stream(self, target, true) {
return Ok(Some(i));
}
self.flush_all(reader_buf)?;
let child_opt: Option<ReadPipeChild> = match 'try_19: {
let raw_cmd: RawCommand = match rt::sys::raw_shell_command_for(rt::path::host_flavor(), target) { Ok(v) => v, Err(e) => break 'try_19 Err(e) };
let opts: SpawnOptions = st_shell_spawn_opts(self, StdinMode::Inherit);
Ok(Some(match rt::sys::spawn_stdout_raw(&raw_cmd, &opts) { Ok(v) => v, Err(e) => break 'try_19 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => None, };
let r: InputReader = match child_opt {
None => return Ok(None),
Some(child) => {
let rid: u32 = st_next_reader_id(self);
let mut ir: InputReader = InputReader::closed(rid);
ir.reset_source(ReaderSource::Pipe(child));
ir
},
};
let entry: InStreamEntry = InStreamEntry { active: true, key: st_bytes_copy(target), is_pipe: true, reader: r };
Ok(Some(st_alloc_in_stream_slot(self, entry)))
}
}

impl StreamTable {
/// Closes a named file or pipe stream (`close(name)`), returning `-1` when not open.
pub fn close_named(&mut self, name: &[u8]) -> i32 {
if let Some(idx) = st_find_out_file(self, name) {
let ok: bool = matches!(st_flush_out_file_idx(self, idx, false), None);
let old_fd: Option<Fd> = std::mem::replace(&mut self.out_files[idx as usize].fd, None);
let had_fd: bool = matches!(old_fd, Some(_));
st_drop_fd(old_fd);
if had_fd && self.out_files[idx as usize].is_regular && self.open_out_fd_count > 0 {
self.open_out_fd_count -= 1;
}
if let Ok(ps) = bytes_to_str(&self.out_files[idx as usize].path) {
let _ = self.out_file_idx.remove(&ps);
}
self.out_files[idx as usize].active = false;
self.out_files[idx as usize].buf = Bytes::new();
self.out_files[idx as usize].path.clear();
self.free_out_files.push(idx);
return if ok {
0
} else {
-1
};
}
if let Some(i) = st_find_out_pipe(self, name) {
let flush_res: PipeFlush = st_flush_out_pipe_idx(self, i);
let old_c: Option<PipeChild> = std::mem::replace(&mut self.out_pipes[i as usize].child, None);
let mut rc: i32 = match old_c {
Some(c) => match 'try_20: {
Ok(st_exit_to_status(match rt::PipeChild::close_exit(c) { Ok(v) => v, Err(e) => break 'try_20 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => -1, },
None => 0,
};
if matches!(flush_res, PipeFlush::Err) && rc == 0 {
rc = -1;
}
self.out_pipes[i as usize].active = false;
self.out_pipes[i as usize].broken = false;
self.out_pipes[i as usize].buf = Bytes::new();
self.out_pipes[i as usize].cmd.clear();
self.free_out_pipes.push(i);
return rc;
}
for i in 0..self.in_streams.len() as u64 {
if self.in_streams[i as usize].active && rt::bytes::eq(&self.in_streams[i as usize].key, name) {
let prev: ReaderSource = self.in_streams[i as usize].reader.take_source(ReaderSource::Closed);
self.in_streams[i as usize].reader.buf = std::rc::Rc::new(Bytes::new());
let rc: i32 = match prev {
ReaderSource::Pipe(child) => match 'try_22: {
Ok(st_exit_to_status(match rt::ReadPipeChild::close(child) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => -1, },
ReaderSource::File(fd) => {
rt::sys::fs::close_quiet(fd);
0
},
ReaderSource::Closed | ReaderSource::Stdin | ReaderSource::Mem => 0,
};
self.in_streams[i as usize].active = false;
self.in_streams[i as usize].is_pipe = false;
self.in_streams[i as usize].key.clear();
self.free_in_streams.push(i);
if self.last_in_idx == i {
self.last_in_idx = u64::MAX;
}
return rc;
}
}
-1
}
}

pub(crate) fn st_exit_to_status(ex: Exit) -> i32 {
match ex {
Exit::Code(code) => code as i32,
Exit::Signal(number) => 256 + number as i32,
Exit::Unknown => -1,
}
}

impl StreamTable {
/// Executes POSIX `system(cmd)` with inherited stdio after flushing open output streams.
pub fn run_system(&mut self, cmd: &[u8], reader_buf: &[u8]) -> Result<i32, RuntimeError> {
if self.safe_mode {
return Err(RuntimeError { msg: Str::lit("system() is forbidden in safe mode"), safe: true });
}
self.flush_all(reader_buf)?;
if cmd.is_empty() {
return Ok(0);
}
let ex_opt: Option<Exit> = match 'try_23: {
let raw_cmd: RawCommand = match rt::sys::raw_shell_command_for(rt::path::host_flavor(), cmd) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
let opts: SpawnOptions = st_shell_spawn_opts(self, StdinMode::Inherit);
Ok(Some(match rt::sys::run_raw_inherit(&raw_cmd, &opts) { Ok(v) => v, Err(e) => break 'try_23 Err(e) }))
} { Ok(v) => v, Err(IoError { .. }) => None, };
match ex_opt {
None => Ok(-1),
Some(ex) => Ok(st_exit_to_status(ex)),
}
}
}

pub(crate) fn close_out_file(entry: OutFileEntry) {
let OutFileEntry { fd, buf, .. } = entry;
match fd {
Some(f) => {
if !buf.is_empty() {
let _ = rt::sys::fs::write_all(f, &buf).ok();
}
rt::sys::fs::close_quiet(f);
},
None => {},
}
}

pub(crate) fn close_out_pipe(entry: OutPipeEntry) {
let OutPipeEntry { child, buf, broken, .. } = entry;
match child {
Some(c) => {
let mut pc: PipeChild = c;
if !broken && !buf.is_empty() {
let _ = rt::PipeChild::write_all(&mut pc, &buf).ok();
}
let _ = rt::PipeChild::close_exit(pc).ok();
},
None => {},
}
}

pub(crate) fn close_in_stream(entry: InStreamEntry) {
let InStreamEntry { reader, .. } = entry;
InputReader::close(reader);
}

impl StreamTable {
/// Consumes `st` and closes every linear file descriptor, output pipe, and input stream,
/// continuing past individual close failures so no handle leaks, then restores any scoped
/// `SIGPIPE` guard last.
pub fn close_all(self) {
let StreamTable { sigpipe_guard, out_files, out_pipes, in_streams, .. } = self;
for entry in out_files {
close_out_file(entry);
}
for entry in out_pipes {
close_out_pipe(entry);
}
for entry in in_streams {
close_in_stream(entry);
}
st_drop_sigpipe_guard(sigpipe_guard);
}
}
