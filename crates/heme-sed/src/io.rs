//! `apps/bsed/io.blood`.
use crate::*;

/// One record lifted out of the current file, before `next_line` adds the lookahead facts.
/// `last_of_file` is only ever set when the file provably has nothing after the record
/// (the stream answered end of file and no buffered byte is left).
#[derive(Clone, Copy, Debug)]
pub(crate) struct IoRawRec {
pub(crate) has_line: bool,
pub(crate) chomped: bool,
pub(crate) new_file: bool,
pub(crate) file_idx: u64,
pub(crate) last_of_file: bool,
}

/// Host-level operations missing from `std.sys.Stdio` and `std.sys.Fs` today:
/// byte-exact writes to standard error (`w /dev/stderr`, preserving non-UTF-8 bytes, `-z` NUL
/// records, and chomped final lines without `Stdio.eprintln`'s trailing newline) and applying
/// POSIX permission bits to an open `-i` temporary descriptor across `umask`.
pub trait SedHost: Send + Sync {
fn write_err(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::service::undefined("SedHost.write_err")
}
fn chmod_temp(&self, fd: Fd, mode: u32) {
rt::service::undefined("SedHost.chmod_temp")
}
}
pub static SED_HOST: rt::service::Service<dyn SedHost> = rt::service::Service::new();
pub mod sed_host {
use super::*;
pub fn write_err(bytes: &[u8]) -> Result<(), IoError> {
match SED_HOST.active() {
Some(layer) => layer.write_err(bytes),
None => SED_HOST.required("SedHost").write_err(bytes),
}
}
pub fn chmod_temp(fd: Fd, mode: u32) {
match SED_HOST.active() {
Some(layer) => layer.chmod_temp(fd, mode),
None => SED_HOST.required("SedHost").chmod_temp(fd, mode),
}
}
}

/// Pure no-op [[SedHost]] for in-memory slice runners that never touch host descriptors.
pub struct NullSedHost;
impl NullSedHost {
pub fn provide() -> rt::service::Provided {
SED_HOST.provide_fixed(&(&Self as &dyn SedHost))
}
}
impl SedHost for NullSedHost {
fn write_err(&self, _bytes: &[u8]) -> Result<(), IoError> {
Ok(())
}
fn chmod_temp(&self, _fd: Fd, _mode: u32) {
}
}

// ---------------------------------------------------------------------------
// `std.sys.Fs` / `std.sys.Stdio` helpers
// ---------------------------------------------------------------------------
/// Closes every descriptor in `fds`, ignoring secondary close errors on cleanup paths.
pub(crate) fn close_fd_vec_quiet(fds: Vec<Fd>) {
for fd in fds {
rt::sys::fs::close_quiet(fd);
}
}

/// Closes every descriptor in `fds`, returning the first close error (`code: 4`) while still
/// closing any remaining descriptors.
pub(crate) fn close_fd_vec_checked(fds: Vec<Fd>) -> Option<SedError> {
let mut err: Option<SedError> = None;
for fd in fds {
let ok: bool = match 'try_3: {
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !ok && matches!(err, None) {
err = Some(make_error_code("close error", 4));
}
}
err
}

/// Opens `path` read-only through `std.sys.Fs` and refuses directories up front so both the fast
/// plans and the VM report `Is a directory` consistently at open time.
pub(crate) fn io_open_read_fd(path: &str) -> Result<Fd, IoError> {
let fd: Fd = rt::sys::fs::open(path, OpenHow::Read)?;
let st: Stat = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => {
rt::sys::fs::close_quiet(fd);
return Err(e.with_path(path));
}, };
if matches!(st.kind, FileKind::Dir) {
rt::sys::fs::close_quiet(fd);
return Err(rt::sys::io(IoKind::IsDir, path));
}
Ok(fd)
}

/// Opens (creating and truncating) `path` for writing with POSIX mode `0666` before the umask,
/// as GNU sed opens every `w` target at startup.
pub(crate) fn io_open_write_fd(path: &str) -> Result<Fd, SedError> {
Ok(match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(path), OpenHow::Truncate, 438) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(make_error_code(&rt::text(&[&"couldn't open file ", &path, &": ", &kind.message()]), 4)), })
}

/// Writes all of `data` to `fd`, failing `SedError` (`code: 4`) on any error.
pub(crate) fn io_write_fd_or_fail(fd: Fd, data: &[u8]) -> Result<(), SedError> {
if data.is_empty() {
return Ok(());
}
match rt::sys::fs::write_all(fd, data) { Ok(()) => {}, Err(IoError { .. }) => return Err(make_error_code("write error", 4)), };
Ok(())
}

/// Writes all of `data` to standard output, answering `.BrokenPipe` if the reader closed it and
/// failing `SedError` (`code: 4`) on any other write error.
pub(crate) fn io_write_stdout_status(data: &[u8]) -> Result<WriteStatus, SedError> {
if data.is_empty() {
return Ok(WriteStatus::Ok);
}
Ok(match 'try_4: {
match rt::sys::stdio::write_out(data) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(WriteStatus::Ok)
} { Ok(v) => v, Err(IoError { kind, .. }) => if matches!(kind, IoKind::BrokenPipe) {
WriteStatus::BrokenPipe
} else {
return Err(make_error_code("write error", 4));
}, })
}

/// Writes all of `data` byte-for-byte to standard error via [[SedHost]], failing `SedError`
/// (`code: 4`) on any write error.
pub(crate) fn io_write_stderr_or_fail(data: &[u8]) -> Result<(), SedError> {
if data.is_empty() {
return Ok(());
}
match sed_host::write_err(data) { Ok(()) => {}, Err(IoError { .. }) => return Err(make_error_code("write error", 4)), };
Ok(())
}

// ---------------------------------------------------------------------------
// OutWriter
// ---------------------------------------------------------------------------
/// The sink every print path writes into: standard output (`fd_slot` empty, routed through
/// `std.sys.Stdio.write_out`) or an `-i` temporary file (`fd_slot` holding its owned `std.os.Fd`,
/// routed through `std.sys.Fs.write_all`). Writes gather in an `IO_BUF_CAP` buffer; a transfer of
/// `IO_BUF_CAP / 4` bytes or more goes straight to the sink, so a large block is never copied twice.
///
/// Every write either lands or fails `SedError`, for the fast plans and the VM alike. The one
/// quiet stop is stdout's reader going away: that latches `broken_pipe` and every later write
/// answers `.BrokenPipe` without another syscall. An `-i` temporary has no reader to lose, so any
/// write failure there aborts the edit before `commit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutSink {
Stdout,
File,
SyncedFile,
Buffer,
}

#[derive(Debug)]
pub struct OutWriter {
pub sink: OutSink,
pub fd_slot: Vec<Fd>,
pub buf: Bytes,
pub unbuffered: bool,
pub broken_pipe: bool,
}

impl OutWriter {
/// A buffered writer on standard output.
pub fn stdout(buffering: Buffering) -> OutWriter {
OutWriter { sink: OutSink::Stdout, fd_slot: Vec::new(), buf: Bytes::with_capacity(IO_BUF_CAP as usize), unbuffered: matches!(buffering, Buffering::Unbuffered), broken_pipe: false }
}
}

impl OutWriter {
/// A buffered writer taking ownership of an open file descriptor (flushed, not synced, on `close`).
pub fn for_fd(fd: Fd, buffering: Buffering) -> OutWriter {
let mut slot: Vec<Fd> = Vec::new();
slot.push(fd);
OutWriter { sink: OutSink::File, fd_slot: slot, buf: Bytes::with_capacity(IO_BUF_CAP as usize), unbuffered: matches!(buffering, Buffering::Unbuffered), broken_pipe: false }
}
}

impl OutWriter {
/// A buffered writer taking ownership of an `-i` temporary descriptor, synced with
/// `SyncMode.Stable` before `close` returns.
pub(crate) fn for_synced_fd(fd: Fd, buffering: Buffering) -> OutWriter {
let mut w = OutWriter::for_fd(fd, buffering);
w.sink = OutSink::SyncedFile;
w
}
}

/// An in-memory writer that retains every written byte in `buf` without touching `Stdio` or `Fs` (for tests).
pub(crate) fn out_writer_buffer() -> OutWriter {
OutWriter { sink: OutSink::Buffer, fd_slot: Vec::new(), buf: Bytes::new(), unbuffered: false, broken_pipe: false }
}

/// Appends any bytes accumulated in `w.buf` to `dst` and clears `w.buf`.
pub(crate) fn out_writer_drain_into(w: &mut OutWriter, dst: &mut Bytes) {
if !w.buf.is_empty() {
rt::push_bytes(dst, &w.buf);
w.buf.clear();
}
}

impl OutWriter {
/// Whether this writer targets standard output rather than an owned `-i` file descriptor.
pub fn is_stdout(&self) -> bool {
matches!(self.sink, OutSink::Stdout)
}
}

impl OutWriter {
/// Writes `data` straight to the underlying sink and latches a broken pipe on stdout.
pub(crate) fn raw_write(&mut self, data: &[u8]) -> Result<WriteStatus, SedError> {
if self.fd_slot.is_empty() {
let st: WriteStatus = match 'try_5: {
match rt::sys::stdio::write_out(data) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(WriteStatus::Ok)
} { Ok(v) => v, Err(IoError { kind, .. }) => if matches!(kind, IoKind::BrokenPipe) {
WriteStatus::BrokenPipe
} else {
return Err(make_error_code("write error", 4));
}, };
if matches!(st, WriteStatus::BrokenPipe) {
self.broken_pipe = true;
}
return Ok(st);
}
let fds = &self.fd_slot[..];
io_write_fd_or_fail(fds[0], data)?;
Ok(WriteStatus::Ok)
}
}

impl OutWriter {
/// Hands `data` to the sink: buffered below `IO_BUF_CAP / 4`, direct at or above it.
pub fn write_bytes(&mut self, data: &[u8]) -> Result<WriteStatus, SedError> {
if self.broken_pipe {
return Ok(WriteStatus::BrokenPipe);
}
if data.is_empty() {
return Ok(WriteStatus::Ok);
}
if matches!(self.sink, OutSink::Buffer) {
rt::push_bytes(&mut self.buf, data);
return Ok(WriteStatus::Ok);
}
if self.unbuffered || data.len() as u64 >= IO_BUF_CAP / 4 {
let pending: WriteStatus = self.flush()?;
if matches!(pending, WriteStatus::BrokenPipe) {
return Ok(WriteStatus::BrokenPipe);
}
return self.raw_write(data);
}
if self.buf.len() as u64 + data.len() as u64 > IO_BUF_CAP {
let pending: WriteStatus = self.flush()?;
if matches!(pending, WriteStatus::BrokenPipe) {
return Ok(WriteStatus::BrokenPipe);
}
}
rt::push_bytes(&mut self.buf, data);
Ok(WriteStatus::Ok)
}
}

impl OutWriter {
/// Empties the buffer into the sink. The buffer is cleared either way; a pipe that closed on
/// stdout latches `broken_pipe` so the next write answers without touching the kernel.
pub fn flush(&mut self) -> Result<WriteStatus, SedError> {
if matches!(self.sink, OutSink::Buffer) {
return Ok(WriteStatus::Ok);
}
if self.broken_pipe {
return Ok(WriteStatus::BrokenPipe);
}
if self.buf.is_empty() {
return Ok(WriteStatus::Ok);
}
let st: WriteStatus = if self.fd_slot.is_empty() {
match 'try_6: {
match rt::sys::stdio::write_out(&self.buf) { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(WriteStatus::Ok)
} { Ok(v) => v, Err(IoError { kind, .. }) => if matches!(kind, IoKind::BrokenPipe) {
WriteStatus::BrokenPipe
} else {
self.buf.clear();
return Err(make_error_code("write error", 4));
}, }
} else {
let fds = &self.fd_slot[..];
match 'try_7: {
match rt::sys::fs::write_all(fds[0], &self.buf) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(WriteStatus::Ok)
} { Ok(v) => v, Err(IoError { .. }) => {
self.buf.clear();
return Err(make_error_code("write error", 4));
}, }
};
self.buf.clear();
if matches!(st, WriteStatus::BrokenPipe) {
self.broken_pipe = true;
}
Ok(st)
}
}

impl OutWriter {
/// Flushes any buffered bytes, syncs the owned descriptor to stable storage when created by
/// `InPlaceTarget.begin`, and closes it. Still closes the descriptor if flushing or syncing fails,
/// reporting the earliest `SedError` (`code: 4`) without masking it behind a secondary close error.
pub fn close(mut self) -> Result<(), SedError> {
let mut first_err: Option<SedError> = match 'try_8: {
let _ = match self.flush() { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e.clone()), };
let sync: Option<SyncMode> = match self.sink {
OutSink::SyncedFile => Some(SyncMode::Stable),
OutSink::Stdout | OutSink::File | OutSink::Buffer => None,
};
if matches!(first_err, None) {
if let Some(mode) = sync && !self.fd_slot.is_empty() {
let fds = &self.fd_slot[..];
first_err = match 'try_9: {
match rt::sys::fs::sync(fds[0], mode) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
Ok(None)
} { Ok(v) => v, Err(IoError { .. }) => Some(make_error_code("sync error", 4)), };
}
}
let OutWriter { fd_slot, .. } = self;
if let Some(e) = &first_err {
close_fd_vec_quiet(fd_slot);
return Err(e.clone());
}
if let Some(e) = close_fd_vec_checked(fd_slot) {
return Err(e);
};
Ok(())
}
}

impl OutWriter {
/// Closes the writer's owned descriptor (if any), ignoring close errors on abort paths.
pub fn close_quiet(self) {
let OutWriter { fd_slot, .. } = self;
close_fd_vec_quiet(fd_slot);
}
}

// ---------------------------------------------------------------------------
// WriteFileTable (`w`, `W`, `s///w`)
// ---------------------------------------------------------------------------
/// Where a `w`/`W`/`s///w` target routes its bytes: standard output, standard error, or an owned
/// file descriptor in `WriteFileTable.fds`. Neither standard stream opens or closes a descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WriteSink {
Stdout,
Stderr,
File(u64),
}

/// Every `w` target of the program, opened and truncated once at startup so a later failing
/// script never leaves a half-created file, each with its own `IO_BUF_CAP` staging buffer.
#[derive(Debug)]
pub struct WriteFileTable {
pub sinks: Vec<WriteSink>,
pub fds: Vec<Fd>,
pub bufs: Vec<Bytes>,
pub stdout_broken_pipe: bool,
pub unbuffered: bool,
}

impl WriteFileTable {
/// Whether target `idx` routes to `/dev/stdout`.
pub fn is_stdout(&self, idx: WriteFileId) -> bool {
let i: u64 = idx.raw as u64;
i < self.sinks.len() as u64 && matches!(self.sinks[i as usize], WriteSink::Stdout)
}
}

impl WriteFileTable {
/// Opens every `path` (truncating it, as GNU sed does even for a write never executed) and
/// maps `/dev/stdout` and `/dev/stderr` to standard-stream sinks so standard streams are never closed.
pub fn open_all(paths: &[Str], buffering: Buffering) -> Result<WriteFileTable, SedError> {
let mut sinks: Vec<WriteSink> = Vec::with_capacity(paths.len());
let mut fds: Vec<Fd> = Vec::new();
let mut bufs: Vec<Bytes> = Vec::with_capacity(paths.len());
for i in 0..paths.len() as u64 {
let path = &paths[i as usize];
if path == "/dev/stdout" {
sinks.push(WriteSink::Stdout);
} else if path == "/dev/stderr" {
sinks.push(WriteSink::Stderr);
} else {
let opened: Result<Fd, SedError> = match 'try_11: {
Ok(Ok(match io_open_write_fd(path) { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match opened {
Ok(fd) => {
let fd_idx: u64 = fds.len() as u64;
fds.push(fd);
sinks.push(WriteSink::File(fd_idx));
},
Err(err) => {
close_fd_vec_quiet(fds);
return Err(err);
},
}
}
bufs.push(Bytes::with_capacity(IO_BUF_CAP as usize));
}
Ok(WriteFileTable { sinks, fds, bufs, stdout_broken_pipe: false, unbuffered: matches!(buffering, Buffering::Unbuffered) })
}
}

/// Empties slot `i`'s buffer into its sink, then clears it.
pub(crate) fn io_flush_write_slot(t: &mut WriteFileTable, i: u64) -> Result<(), SedError> {
if t.bufs[i as usize].is_empty() {
return Ok(());
}
match t.sinks[i as usize] {
WriteSink::Stdout => {
if t.stdout_broken_pipe {
t.bufs[i as usize].clear();
return Ok(());
}
let res: Result<WriteStatus, SedError> = match 'try_12: {
Ok(Ok(match io_write_stdout_status(&t.bufs[i as usize]) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
t.bufs[i as usize].clear();
match &res {
Ok(st) => { if matches!(*st, WriteStatus::BrokenPipe) {
t.stdout_broken_pipe = true;
}; Ok(()) },
Err(err) => Err(err.clone()),
}
},
WriteSink::Stderr => {
let res: Option<SedError> = match 'try_13: {
match io_write_stderr_or_fail(&t.bufs[i as usize]) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
t.bufs[i as usize].clear();
if let Some(err) = &res {
return Err(err.clone());
};
Ok(())
},
WriteSink::File(fd_idx) => {
let fds = &t.fds[..];
let res: Option<SedError> = match 'try_14: {
match io_write_fd_or_fail(fds[fd_idx as usize], &t.bufs[i as usize]) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
t.bufs[i as usize].clear();
if let Some(err) = &res {
return Err(err.clone());
};
Ok(())
},
}
}

impl WriteFileTable {
/// Appends one output line to target `idx`: `data`, then `sep` when `Some`.
pub fn write_line(&mut self, idx: WriteFileId, data: &[u8], sep: Option<u8>) -> Result<(), SedError> {
let i: u64 = idx.raw as u64;
if i >= self.sinks.len() as u64 {
return Err(make_error("write file index out of range"));
}
match self.sinks[i as usize] {
WriteSink::Stdout => {
if self.stdout_broken_pipe {
return Ok(());
}
match sep {
Some(b) => {
self.bufs[i as usize].clear();
rt::push_bytes(&mut self.bufs[i as usize], data);
rt::push_byte(&mut self.bufs[i as usize], b);
io_flush_write_slot(self, i)
},
None => {
let st: WriteStatus = io_write_stdout_status(data)?;
if matches!(st, WriteStatus::BrokenPipe) {
self.stdout_broken_pipe = true;
};
Ok(())
},
}
},
WriteSink::Stderr => {
match sep {
Some(b) => {
self.bufs[i as usize].clear();
rt::push_bytes(&mut self.bufs[i as usize], data);
rt::push_byte(&mut self.bufs[i as usize], b);
io_flush_write_slot(self, i)
},
None => io_write_stderr_or_fail(data),
}
},
WriteSink::File(fd_idx) => {
if data.len() as u64 + 1 >= IO_BUF_CAP {
io_flush_write_slot(self, i)?;
let fds = &self.fds[..];
io_write_fd_or_fail(fds[fd_idx as usize], data)?;
if let Some(b) = sep {
let one: [u8; 1] = [b];
io_write_fd_or_fail(fds[fd_idx as usize], &one)?;
}
return Ok(());
}
if self.bufs[i as usize].len() as u64 + data.len() as u64 + 1 > IO_BUF_CAP {
io_flush_write_slot(self, i)?;
}
rt::push_bytes(&mut self.bufs[i as usize], data);
if let Some(b) = sep {
rt::push_byte(&mut self.bufs[i as usize], b);
}
if self.unbuffered {
io_flush_write_slot(self, i)?;
};
Ok(())
},
}
}
}

pub(crate) fn io_flush_all_write_slots(t: &mut WriteFileTable) -> Option<SedError> {
let mut first_err: Option<SedError> = None;
for i in 0..t.sinks.len() as u64 {
let step: Option<SedError> = match 'try_16: {
match io_flush_write_slot(t, i) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
if matches!(first_err, None) && matches!(step, Some(_)) {
first_err = step;
}
}
first_err
}

impl WriteFileTable {
/// Empties every buffered `w` slot into its sink while keeping descriptors open and leaving
/// caller-tracked pending separators intact. Returns the first write error, if any.
pub fn flush_all(&mut self) -> Result<(), SedError> {
if let Some(e) = io_flush_all_write_slots(self) {
return Err(e);
};
Ok(())
}
}

impl WriteFileTable {
/// Empties every buffer and closes every descriptor this table opened.
pub fn flush_and_close(mut self) -> Result<(), SedError> {
let flush_err: Option<SedError> = io_flush_all_write_slots(&mut self);
let WriteFileTable { fds, .. } = self;
let close_err: Option<SedError> = close_fd_vec_checked(fds);
if let Some(e) = &flush_err {
return Err(e.clone());
}
if let Some(e) = &close_err {
return Err(e.clone());
};
Ok(())
}
}

impl WriteFileTable {
/// Closes every descriptor this table opened without flushing (error-abort cleanup).
pub fn close_quiet(self) {
let WriteFileTable { fds, .. } = self;
close_fd_vec_quiet(fds);
}
}

// ---------------------------------------------------------------------------
// ChunkSource
// ---------------------------------------------------------------------------
/// Where a whole-buffer scan gets its bytes: standard input (`fd_slot` empty) or an opened file
/// (`fd_slot` holding its `std.os.Fd`), streamed through one `IO_BUF_CAP` buffer so peak RSS stays
/// at a couple of buffers regardless of input size.
#[derive(Debug)]
pub struct ChunkSource {
pub fd_slot: Vec<Fd>,
pub buf: Bytes,
}

impl ChunkSource {
/// Standard input as a streaming source.
pub fn open_stdin() -> ChunkSource {
ChunkSource { fd_slot: Vec::new(), buf: Bytes::with_capacity(IO_BUF_CAP as usize) }
}
}

impl ChunkSource {
/// Opens `path` for whole-buffer scanning: `-` is standard input and every other path opens
/// through `std.sys.Fs`.
pub fn open_file(path: &str) -> Result<ChunkSource, IoError> {
if path == "-" {
return Ok(ChunkSource::open_stdin());
}
let fd: Fd = io_open_read_fd(path)?;
let mut slot: Vec<Fd> = Vec::new();
slot.push(fd);
Ok(ChunkSource { fd_slot: slot, buf: Bytes::with_capacity(IO_BUF_CAP as usize) })
}
}

impl ChunkSource {
/// Appends one chunk read onto `s.buf` through `std.sys.Stdio` or `std.sys.Fs`; `0` is EOF.
pub fn read_more(&mut self) -> Result<u64, SedError> {
bytes_reserve(&mut self.buf, IO_BUF_CAP);
Ok(match 'try_17: {
Ok(if self.fd_slot.is_empty() {
match rt::sys::stdio::read_in(&mut self.buf) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }
} else {
let fds = &self.fd_slot[..];
match rt::sys::fs::read_some(fds[0], &mut self.buf) { Ok(v) => v, Err(e) => break 'try_17 Err(e) }
})
} { Ok(v) => v, Err(IoError { kind, .. }) => return Err(make_error_code(&rt::text(&[&"read error: ", &kind.message()]), 4)), })
}
}

impl ChunkSource {
/// Releases any descriptor this source owns, ignoring cleanup errors.
pub fn close_quiet(self) {
let ChunkSource { fd_slot, .. } = self;
close_fd_vec_quiet(fd_slot);
}
}

// ---------------------------------------------------------------------------
// LineReader
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookahead {
None,
LastLine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReaderSource {
Closed,
Stdin,
File,
Memory,
}

/// What `LineReader.next_line` handed back: whether there was a line, whether it carried its
/// separator, whether it is the last line `$` and `-s` must see, and which input file it is the
/// first line of (so the caller can reset per-file state and print `F`).
#[derive(Clone, Copy, Debug)]
pub struct LineReadResult {
pub has_line: bool,
pub chomped: bool,
pub is_last: bool,
pub new_file: bool,
pub file_idx: u64,
}

/// The multi-file line cursor behind `vm.blood`: combined (one stream over every file) or
/// separate (`-s`) semantics, with one record of lookahead so `is_last` is exact for both `$`
/// and a per-file last line. Each field of the record is captured while its file's 256 KiB
/// buffer is loaded, so a line that spans reads is stitched together in `pending_line` once.
#[derive(Debug)]
pub struct LineReader {
pub files: Vec<Str>,
pub cur_file: u64,
pub source: ReaderSource,
pub fd_slot: Vec<Fd>,
pub buf: Bytes,
pub pos: u64,
pub fd_eof: bool,
pub sep: u8,
pub mode: RunMode,
pub lookahead: Lookahead,
pub has_pending: bool,
pub pending_line: Bytes,
pub pending_chomped: bool,
pub pending_new_file: bool,
pub pending_file_idx: u64,
pub pending_is_file_last: bool,
pub had_error: bool,
}

impl LineReader {
/// A reader over `files` (an empty list means standard input). The lookahead is always on in
/// separate mode, because `-s` needs every file's last line even when the script has no `$`,
/// stopping at the current file's EOF so the next file is not opened before `q`/`Q` runs.
pub fn new(files: &[Str], sep: LineSep, mode: RunMode, lookahead: Lookahead) -> LineReader {
let own: Vec<Str> = if files.is_empty() {
vec![Str::lit("-")]
} else {
files.iter().map(|f| rt::owned(&f)).collect::<Vec<_>>()
};
LineReader { files: own, cur_file: 0, source: ReaderSource::Closed, fd_slot: Vec::new(), buf: Bytes::with_capacity(IO_BUF_CAP as usize), pos: 0, fd_eof: false, sep: sep_byte(sep), mode, lookahead, has_pending: false, pending_line: Bytes::with_capacity(IO_BUF_CAP as usize), pending_chomped: false, pending_new_file: false, pending_file_idx: 0, pending_is_file_last: false, had_error: false }
}
}

/// A reader over an in-memory block (unit tests): no descriptor, every record already loaded.
pub(crate) fn line_reader_from_bytes(input: &[u8], sep: LineSep) -> LineReader {
let mut buf: Bytes = Bytes::with_capacity(input.len() + 1);
rt::push_bytes(&mut buf, input);
LineReader { files: Vec::new(), cur_file: 0, source: ReaderSource::Memory, fd_slot: Vec::new(), buf, pos: 0, fd_eof: true, sep: sep_byte(sep), mode: RunMode::Combined, lookahead: Lookahead::LastLine, has_pending: false, pending_line: Bytes::with_capacity(IO_BUF_CAP as usize), pending_chomped: false, pending_new_file: false, pending_file_idx: 0, pending_is_file_last: false, had_error: false }
}

impl LineReader {
/// Closes the file currently being read, if any.
pub(crate) fn close_current(&mut self) {
while !self.fd_slot.is_empty() {
match self.fd_slot.pop().ok_or(NotFound {}) {
Ok(fd) => rt::sys::fs::close_quiet(fd),
Err(NotFound {  }) => break,
}
}
self.source = ReaderSource::Closed;
}
}

impl LineReader {
/// Opens `files[cur_file]`, skipping a file that cannot be opened the way an empty one is
/// skipped. Answers `false` when no file is left.
pub(crate) fn open_current(&mut self) -> bool {
while self.cur_file < self.files.len() as u64 {
let path = &self.files[self.cur_file as usize];
if path == "-" {
self.source = ReaderSource::Stdin;
self.pos = 0;
self.fd_eof = false;
self.buf.clear();
return true;
}
let opened: Result<Fd, IoError> = match 'try_20: {
Ok(Ok(match io_open_read_fd(path) { Ok(v) => v, Err(e) => break 'try_20 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match opened {
Ok(fd) => {
self.fd_slot.push(fd);
self.source = ReaderSource::File;
self.pos = 0;
self.fd_eof = false;
self.buf.clear();
return true;
},
Err(err) => {
self.had_error = true;
rt::sys::stdio::eprintln(&rt::text(&[&"hsed: can't read ", &path, &": ", &err.kind.message()]));
self.cur_file += 1;
},
}
}
false
}
}

impl LineReader {
/// Reads one record of the current file into `pending_line`. When `advance_file` is `true`,
/// advances through empty files and on to the next file at end of file; when `false`, stops at the
/// current file's end of file without opening the next file. An empty file yields no record.
pub(crate) fn read_record(&mut self, advance_file: bool) -> Result<IoRawRec, SedError> {
self.pending_line.clear();
let mut fresh: bool = false;
// The buffer is append-only until the next consume, so a line longer than one read is only
// scanned once per refill: 'searched' marks the first byte no find_byte pass has covered.
let mut searched: u64 = self.pos;
Ok(loop {
if matches!(self.source, ReaderSource::Closed) {
if !advance_file {
break IoRawRec { has_line: false, chomped: false, new_file: false, file_idx: 0, last_of_file: false };
}
if !self.open_current() {
break IoRawRec { has_line: false, chomped: false, new_file: false, file_idx: 0, last_of_file: false };
}
fresh = true;
searched = self.pos;
}
let end: u64 = self.buf.len() as u64;
let hit: u64 = rt::bytes::find_byte(&self.buf, searched, end, self.sep);
if hit < end {
let line = &self.buf[self.pos as usize..hit as usize];
rt::push_bytes(&mut self.pending_line, line);
self.pos = hit + 1;
let last: bool = self.fd_eof && self.pos >= self.buf.len() as u64;
break IoRawRec { has_line: true, chomped: false, new_file: fresh, file_idx: self.cur_file, last_of_file: last };
}
searched = end;
if self.fd_eof {
if end > self.pos {
let line = &self.buf[self.pos as usize..end as usize];
rt::push_bytes(&mut self.pending_line, line);
self.pos = end;
break IoRawRec { has_line: true, chomped: true, new_file: fresh, file_idx: self.cur_file, last_of_file: true };
}
if matches!(self.source, ReaderSource::Memory) {
break IoRawRec { has_line: false, chomped: false, new_file: false, file_idx: 0, last_of_file: false };
}
self.close_current();
self.cur_file += 1;
if !advance_file {
break IoRawRec { has_line: false, chomped: false, new_file: false, file_idx: 0, last_of_file: false };
}
continue;
}
let skip: u64 = self.pos;
if skip > 0 {
self.buf.drain(..skip as usize);
self.pos = 0;
searched = searched - skip;
}
bytes_reserve(&mut self.buf, IO_BUF_CAP);
let got_res: Result<u64, IoError> = match 'try_22: {
let got: u64 = match self.source {
ReaderSource::Stdin => match rt::sys::stdio::read_in(&mut self.buf) { Ok(v) => v, Err(e) => break 'try_22 Err(e) },
ReaderSource::File => {
let fds = &self.fd_slot[..];
match rt::sys::fs::read_some(fds[0], &mut self.buf) { Ok(v) => v, Err(e) => break 'try_22 Err(e) }
},
ReaderSource::Closed | ReaderSource::Memory => 0,
};
Ok(Ok(got))
} { Ok(v) => v, Err(e) => Err(e), };
match &got_res {
Ok(got) => {
if *got == 0 {
self.fd_eof = true;
}
},
Err(err) => {
let cur_name: &str = if self.cur_file < self.files.len() as u64 {
&self.files[self.cur_file as usize]
} else {
"<stdin>"
};
return Err(make_error_code(&rt::text(&[&"read error on ", &cur_name, &": ", &err.kind.message()]), 4));
},
}
})
}
}

impl LineReader {
/// Lifts the next record into `pending_line` and records its flags there.
pub(crate) fn fill_pending(&mut self, advance_file: bool) -> Result<IoRawRec, SedError> {
let rec: IoRawRec = self.read_record(advance_file)?;
self.has_pending = rec.has_line;
self.pending_chomped = rec.chomped;
self.pending_new_file = rec.new_file;
self.pending_file_idx = rec.file_idx;
self.pending_is_file_last = rec.last_of_file;
Ok(rec)
}
}

impl LineReader {
/// Hands the next line to `out` (swapping the two buffers, so the line is not copied again) and
/// refills the one-record lookahead. With no lookahead the reader never reads past the line it
/// returned, so `1q` on a pipe exits without waiting for a line it will not print; `is_last` is
/// then only reported when the file's end was already known. In separate (`-s`) mode, lookahead
/// stops at the current file's EOF so the next file is not opened before `q`/`Q` runs.
pub fn next_line(&mut self, out: &mut Bytes) -> Result<LineReadResult, SedError> {
out.clear();
if !self.has_pending {
let first: IoRawRec = self.fill_pending(true)?;
if !first.has_line {
return Ok(LineReadResult { has_line: false, chomped: false, is_last: false, new_file: false, file_idx: 0 });
}
}
let cur_chomped: bool = self.pending_chomped;
let cur_new_file: bool = self.pending_new_file;
let cur_file_idx: u64 = self.pending_file_idx;
let known_last: bool = self.pending_is_file_last;
std::mem::swap(out, &mut self.pending_line);
self.has_pending = false;
self.pending_is_file_last = false;
let separate: bool = matches!(self.mode, RunMode::Separate);
let look: bool = matches!(self.lookahead, Lookahead::LastLine) || separate;
let is_last: bool = if look {
if separate && known_last {
true
} else {
let nxt: IoRawRec = self.fill_pending(!separate)?;
!nxt.has_line
}
} else {
known_last
};
Ok(LineReadResult { has_line: true, chomped: cur_chomped, is_last, new_file: cur_new_file, file_idx: cur_file_idx })
}
}

impl LineReader {
/// Closes any open input descriptor and consumes the reader.
pub fn close(self) {
let LineReader { fd_slot, .. } = self;
close_fd_vec_quiet(fd_slot);
}
}

// ---------------------------------------------------------------------------
// InPlaceTarget (`-i[SUFFIX]`)
// ---------------------------------------------------------------------------
/// One `-i` edit's publication paths: a sibling temporary file (whose descriptor is handed to an
/// `OutWriter`) and the backup suffix. `commit` renames the flushed, synced, and closed temporary
/// over the original (moving the original aside first when a suffix asks for a backup) and syncs
/// the parent directory; `abort` removes the temporary.
#[derive(Debug)]
pub struct InPlaceTarget {
pub orig_path: Str,
pub tmp_path: Str,
pub suffix: Str,
}

/// An opened in-place edit session: the rename/unlink target paired with the `OutWriter` owning
/// the sibling temporary descriptor.
#[derive(Debug)]
pub struct InPlaceOpen {
pub target: InPlaceTarget,
pub out: OutWriter,
}

/// The backup path a suffix asks for: every `*` in the suffix stands for the original path,
/// otherwise the suffix is appended whole.
pub(crate) fn io_backup_path(orig: &str, suffix: &str) -> Str {
let mut out: Str = Str::with_capacity(orig.len() + suffix.len());
if suffix.contains("*") {
let mut start: u64 = 0;
let mut at: u64 = 0;
while at < suffix.len() as u64 {
if suffix.as_bytes()[at as usize] == b'*' {
out.push_str(&suffix[start as usize..at as usize]);
out.push_str(orig);
start = at + 1;
}
at += 1;
}
out.push_str(&suffix[start as usize..suffix.len()]);
} else {
out.push_str(orig);
out.push_str(suffix);
}
out
}

/// Parent directory of `path` under the host path flavor. Returns `""` for bare relative names
/// such as `"rel.txt"` (meaning the working directory in `Fs.sync_dir_os` and `std.os.temp_name`),
/// falling back to `"."` only when `std.path.parent_in` fails `NotFound` (empty or root paths).
pub(crate) fn parent_dir(path: &str) -> Str {
match rt::path::parent_in(rt::path::host_flavor(), path) { Ok(v) => v, Err(NotFound {  }) => Str::lit("."), }
}

/// Flushes directory metadata at `dir`, failing `SedError` (`code: 4`) on I/O error.
pub(crate) fn sync_dir(dir: &str) -> Result<(), SedError> {
match rt::sys::fs::sync_dir_os(&rt::OsPath::from_str(dir)) { Ok(()) => {}, Err(IoError { .. }) => return Err(make_error_code("cannot sync directory", 4)), };
Ok(())
}

/// Flushes directory metadata at `dir`, ignoring errors on rollback paths.
pub(crate) fn sync_dir_quiet(dir: &str) {
sync_dir(dir).unwrap_or_else(|_| ());
}

/// Renames `from` to `to` through `std.sys.Fs`, unlinking `tmp` and failing `SedError` on error.
pub(crate) fn io_rename_or_abort(from: &str, to: &str, tmp: &str) -> Result<(), SedError> {
match rt::sys::fs::rename(from, to) { Ok(()) => {}, Err(IoError { .. }) => {
let _removed: bool = match 'try_24: {
match rt::sys::fs::remove(tmp) { Ok(v) => v, Err(e) => break 'try_24 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
return Err(make_error_code("cannot rename file", 4));
}, };
Ok(())
}

impl InPlaceTarget {
/// Creates the sibling temporary file (`.NAME.heme-tmp-PID-N` in the original's directory)
/// exclusively with mode `0600` through `std.sys.Fs`, applies the original's permission bits via
/// [[SedHost]], and returns both the publication target and the `OutWriter` owning its `Fd`
/// (which syncs the descriptor with `SyncMode.Stable` on `close`).
pub fn begin(path: &str, suffix: &str, buffering: Buffering) -> Result<InPlaceOpen, SedError> {
let flavor: PathFlavor = rt::path::host_flavor();
if path.is_empty() || rt::path::is_sep_in(flavor, path.as_bytes()[path.len() - 1]) {
return Err(make_error_code("cannot edit a directory", 4));
}
let st: Stat = match rt::sys::fs::stat_follow_os(&rt::OsPath::from_str(path)) { Ok(v) => v, Err(IoError { .. }) => return Err(make_error_code("cannot stat input file", 2)), };
if matches!(st.kind, FileKind::Dir) {
return Err(make_error_code("cannot edit a directory", 4));
}
if !matches!(st.kind, FileKind::File) {
return Err(make_error_code("not a regular file", 4));
}
let leaf: Str = match rt::path::file_name_in(flavor, path) { Ok(v) => v, Err(NotFound {  }) => return Err(make_error_code("cannot edit a directory", 4)), };
let dir = parent_dir(path);
let probe_fd: Fd = match rt::sys::fs::open(path, OpenHow::Read) { Ok(v) => v, Err(IoError { .. }) => return Err(make_error_code("cannot open input file", 2)), };
rt::sys::fs::close_quiet(probe_fd);
let (pid, seed): (i32, u64) = rt::sys::fs::temp_seed(&leaf);
let mut attempt: u64 = 0;
loop {
let tmp: Str = rt::os::temp_name(&dir, &leaf, pid, seed.wrapping_add(attempt));
let opened: Result<Fd, IoError> = match 'try_26: {
Ok(Ok(match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(&tmp), OpenHow::CreateNew, 384) { Ok(v) => v, Err(e) => break 'try_26 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
match opened {
Ok(fd) => {
if st.mode != 0 {
let orig_mode: u32 = (st.mode & 511) as u32;
sed_host::chmod_temp(fd, orig_mode);
}
let target: InPlaceTarget = InPlaceTarget { orig_path: rt::owned(&path), tmp_path: tmp, suffix: rt::owned(&suffix) };
return Ok(InPlaceOpen { target, out: OutWriter::for_synced_fd(fd, buffering) });
},
Err(err) => {
if !matches!(err.kind, IoKind::Exists) || attempt >= 999 {
return Err(make_error_code("cannot create temporary file", 4));
}
attempt += 1;
},
}
}
}
}

impl InPlaceTarget {
/// Publishes the already-flushed, synced, and closed temporary over the original. When a suffix
/// asks for a backup, moves the original aside first, syncs a distinct backup directory before
/// replacing the original, and tries to restore the original on failure before replacement (with a
/// best-effort directory sync); if restoring the backup also fails, the original can remain under
/// its backup path, which is reported in the error. Syncs the original's parent directory after
/// rename; a failed directory sync after replacement leaves the published file in place.
pub fn commit(&self) -> Result<(), SedError> {
let orig_dir = parent_dir(&self.orig_path);
if !self.suffix.is_empty() {
let backup: Str = io_backup_path(&self.orig_path, &self.suffix);
let backup_dir = parent_dir(&backup);
io_rename_or_abort(&self.orig_path, &backup, &self.tmp_path)?;
let step_err: Option<SedError> = match 'try_27: {
if backup_dir != orig_dir {
match sync_dir(&backup_dir) { Ok(v) => v, Err(e) => break 'try_27 Err(e) };
}
match rt::sys::fs::rename(&self.tmp_path, &self.orig_path) { Ok(()) => {}, Err(IoError { .. }) => break 'try_27 Err(make_error_code("cannot rename file", 4)), };
Ok(None)
} { Ok(v) => v, Err(e) => Some(e), };
if let Some(err) = &step_err {
let restored = match 'try_28: {
match rt::sys::fs::rename(&backup, &self.orig_path) { Ok(v) => v, Err(e) => break 'try_28 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
self.abort();
if restored {
sync_dir_quiet(&orig_dir);
if backup_dir != orig_dir {
sync_dir_quiet(&backup_dir);
}
return Err(err.clone());
}
sync_dir_quiet(&backup_dir);
return Err(make_error_code(&rt::text(&[&err.msg, &" (failed to restore backup ", &backup, &")"]), 4));
}
} else {
io_rename_or_abort(&self.tmp_path, &self.orig_path, &self.tmp_path)?;
}
sync_dir(&orig_dir)
}
}

impl InPlaceTarget {
/// Removes the temporary file, leaving the original untouched.
pub fn abort(&self) {
let _removed: bool = match 'try_29: {
match rt::sys::fs::remove(&self.tmp_path) { Ok(v) => v, Err(e) => break 'try_29 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
}
}

// ---------------------------------------------------------------------------
// `r file` / `R file`
// ---------------------------------------------------------------------------
/// Reads all of `path` into `out` through `std.sys.Fs.read_into` (replacing what `out` held),
/// answering `false` — and leaving `out` alone — when the file cannot be read, which is how GNU
/// sed silently ignores a missing `r`/`R` file.
pub fn read_file_bytes(path: &str, out: &mut Bytes) -> bool {
let mut fresh: Bytes = Bytes::new();
let ok: bool = match 'try_30: {
match rt::sys::fs::read_into(path, &mut fresh) { Ok(v) => v, Err(e) => break 'try_30 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if ok {
*out = fresh;
}
ok
}
