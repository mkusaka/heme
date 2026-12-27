//! `apps/bsort/io.blood`.
use crate::*;

/// Enough to amortize writes without dominating the memory budget of small runs.
pub(crate) const IO_OUT_CAP: u64 = 262_144;

/// Where a sink's bytes go. Opening `-o` is delayed until all required inputs are
/// available; `Open` owns its linear descriptor, so there is no closed state and no
/// raw `i32` standing in for a live file.
#[derive(Debug)]
pub(crate) enum Destination {
Stdout,
Pending(OsPath),
Open(Fd),
}

/// A sink owns at most one descriptor (`Destination.Open`), and only
/// [[io_sink_finish]] or [[io_sink_close_quiet]] can spend it: neither a write nor a
/// flush can leave a closed-looking sink that still holds an unclosed file.
#[derive(Debug)]
pub(crate) struct OutSink {
pub(crate) buf: Bytes,
pub(crate) dest: Destination,
}

pub(crate) fn io_new_sink(dest: Destination) -> OutSink {
OutSink { buf: Bytes::new(), dest }
}

#[inline]
pub(crate) fn io_sink_ensure_buf(sink: &mut OutSink) {
if sink.buf.capacity() == 0 {
bytes_reserve(&mut sink.buf, IO_OUT_CAP);
}
}

pub(crate) fn io_sink_stdout() -> OutSink {
io_new_sink(Destination::Stdout)
}

pub(crate) fn io_stream_sink(path: &Option<OsPath>) -> OutSink {
match path {
Some(p) => io_new_sink(Destination::Pending(p.clone())),
None => io_sink_stdout(),
}
}

pub(crate) fn io_open_output(path: &OsPath) -> Result<Fd, SortFault> {
let shown: Str = path.display_safe();
Ok(match rt::sys::fs::open_os(path, OpenHow::Truncate) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: open failed: ", &shown, &": ", &kind]))), })
}

pub(crate) fn io_sink_file_os(path: &OsPath) -> Result<OutSink, SortFault> {
let opened = io_open_output(path)?;
Ok(io_sink_fd(opened))
}

pub(crate) fn io_sink_temp(path: &OsPath) -> Result<OutSink, SortFault> {
let shown: Str = path.display_safe();
let fd = match rt::sys::fs::open_mode_os(path, OpenHow::CreateNew, 384) { Ok(v) => v, Err(IoError { .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot create temporary file ", &shown]))), };
Ok(io_sink_fd(fd))
}

pub(crate) fn io_sink_fd(opened: Fd) -> OutSink {
io_new_sink(Destination::Open(opened))
}

/// The OS entry point handles a downstream reader leaving after all
/// deferred cleanup has run. Other write errors are always fatal.
pub(crate) fn io_emit_stdout(data: &[u8]) -> Result<(), SortFault> {
let ok = match rt::sys::stdio::write_out_or_broken_pipe(data) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot write to standard output (", &kind, &")"]))), };
if !ok {
return Err(SortFault::BrokenPipe);
};
Ok(())
}

/// Writes `data` through a descriptor the sink keeps open.
pub(crate) fn io_emit_file(fd: Fd, data: &[u8]) -> Result<(), SortFault> {
let result = rt::sys::fs::write_all(fd, data);
if let Err(e) = &result {
let kind = e.kind;
if matches!(kind, IoKind::BrokenPipe) {
return Err(SortFault::BrokenPipe);
}
return Err(SortFault::Io(rt::text(&[&"hsort: cannot write output (", &kind, &")"])));
};
Ok(())
}

pub(crate) fn io_emit(sink: &OutSink, data: &[u8]) -> Result<(), SortFault> {
match &sink.dest {
Destination::Stdout => io_emit_stdout(data),
Destination::Open(fd) => io_emit_file(*fd, data),
Destination::Pending(..) => Err(SortFault::Io(Str::lit("hsort: output is not open"))),
}
}

/// Best-effort kernel `preallocate` on a regular native output file descriptor (`>= 1 MiB`)
/// to cut `ext4` delayed-allocation extent churn during sequential output emission and `close`.
pub(crate) fn io_sink_preallocate(sink: &mut OutSink, total: u64) -> Result<(), SortFault> {
if total < 1_048_576 || matches!(sink.dest, Destination::Stdout) {
return Ok(());
}
io_sink_flush(sink)?;
let Destination::Open(fd) = &sink.dest else {
return Ok(());
};
if !matches!(rt::sys::fs::native_fd(*fd), Some(_)) {
return Ok(());
}
let _ = match 'try_1: {
match rt::os::preallocate(*fd, total) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
Ok(())
}

/// The first flush also opens a deferred output, even for an empty sort.
pub(crate) fn io_sink_flush(sink: &mut OutSink) -> Result<(), SortFault> {
if let Destination::Pending(ref path) = sink.dest {
let fd = io_open_output(path)?;
let prev: Destination = std::mem::replace(&mut sink.dest, Destination::Stdout);
match prev {
Destination::Stdout | Destination::Pending(..) => {},
Destination::Open(old) => rt::sys::close_quiet(old),
}
sink.dest = Destination::Open(fd);
}
if sink.buf.is_empty() {
return Ok(());
}
io_emit(sink, &sink.buf)?;
sink.buf.truncate(0);
Ok(())
}

/// Writes a pre-gathered tile buffer straight to the destination without lazily allocating `sink.buf`.
pub(crate) fn io_sink_write_direct(sink: &mut OutSink, data: &[u8]) -> Result<(), SortFault> {
if data.is_empty() {
return Ok(());
}
io_sink_flush(sink)?;
io_emit(sink, data)
}

pub(crate) fn io_sink_write(sink: &mut OutSink, data: &[u8]) -> Result<(), SortFault> {
if data.len() as u64 >= IO_OUT_CAP {
io_sink_flush(sink)?;
io_emit(sink, data)?;
return Ok(());
}
io_sink_ensure_buf(sink);
if sink.buf.len() as u64 + data.len() as u64 > IO_OUT_CAP {
io_sink_flush(sink)?;
}
rt::push_bytes(&mut sink.buf, data);
Ok(())
}

/// The common case copies one contiguous record, including its delimiter.
/// A record that outgrows the buffer goes straight to the descriptor.
#[inline]
pub(crate) fn io_sink_write_line(sink: &mut OutSink, data: &[u8], off: u64, len: u64, delim: u8) -> Result<(), SortFault> {
let end = off.wrapping_add(len);
if len >= IO_OUT_CAP {
io_sink_flush(sink)?;
if end < data.len() as u64 {
io_emit(sink, &data[off as usize..end.wrapping_add(1) as usize])?;
} else {
io_emit(sink, &data[off as usize..end as usize])?;
rt::push_byte(&mut sink.buf, delim);
}
return Ok(());
}
io_sink_ensure_buf(sink);
if (sink.buf.len() as u64).wrapping_add(len).wrapping_add(1) > IO_OUT_CAP {
io_sink_flush(sink)?;
}
if end < data.len() as u64 {
rt::push_bytes(&mut sink.buf, &data[off as usize..end.wrapping_add(1) as usize]);
Ok(())
} else {
rt::push_bytes(&mut sink.buf, &data[off as usize..end as usize]);
rt::push_byte(&mut sink.buf, delim);
Ok(())
}
}

/// Deferred cleanup spends the descriptor without flushing and never opens a
/// pending path. The sink is consumed, so a descriptor cannot be closed twice.
pub(crate) fn io_sink_close_quiet(sink: OutSink) {
let dest: Destination = sink.dest;
match dest {
Destination::Open(fd) => rt::sys::close_quiet(fd),
Destination::Stdout | Destination::Pending(..) => {},
}
}

/// Surface delayed write and close errors. Both results are captured, so the descriptor
/// is spent on every path before either fault is reported: the caller never has a sink
/// left to clean up.
pub(crate) fn io_sink_finish(mut sink: OutSink) -> Result<(), SortFault> {
let flushed = io_sink_flush(&mut sink);
let dest: Destination = sink.dest;
let close_fault: Option<SortFault> = match dest {
Destination::Open(fd) => match 'try_2: {
match rt::sys::fs::close(fd) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(None)
} { Ok(v) => v, Err(IoError { kind, .. }) => Some(SortFault::Io(rt::text(&[&"hsort: cannot close output file (", &kind, &")"]))), },
Destination::Stdout | Destination::Pending(..) => None,
};
if let Err(fault) = &flushed {
return Err(fault.clone());
}
if let Some(fault) = &close_fault {
return Err(fault.clone());
};
Ok(())
}

/// The `(dev, inode)` pair from `Fs.stat_follow_os` / `Fs.stat_fd` so path identity honors the
/// active `std.sys.Fs` provider (`SystemFs`, `MemFs`, `SimFs`, or decorator layers).
pub(crate) fn io_stat_meta_id(st: Stat) -> (u64, u64) {
(st.dev, st.inode)
}

/// `io_stat_meta_id` of the file `path` refers to (following symlinks via `Fs.stat_follow_os`),
/// or `None` when nothing stands there.
pub(crate) fn io_path_id_os(path: &OsPath) -> Option<(u64, u64)> {
match 'try_3: {
Ok(Some(io_stat_meta_id(match rt::sys::fs::stat_follow_os(path) { Ok(v) => v, Err(e) => break 'try_3 Err(e) })))
} { Ok(v) => v, Err(IoError { .. }) => None, }
}

/// `io_stat_meta_id` of descriptor number `fd_no` via `Fs.stat_fd`. This is the one
/// place a descriptor number is not an owned `Fd`: the question is about standard input,
/// which this run borrows and never closes.
pub(crate) fn io_fd_id(fd_no: i32) -> Option<(u64, u64)> {
let fd: Fd = rt::os::from_raw(fd_no);
let id: Option<(u64, u64)> = match 'try_4: {
Ok(Some(io_stat_meta_id(match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => break 'try_4 Err(e) })))
} { Ok(v) => v, Err(IoError { .. }) => None, };
let _ = rt::os::into_raw(fd);
id
}

/// Whether two `(st_dev, st_ino)` pairs name one file.
pub(crate) fn io_same_id(a: (u64, u64), b: (u64, u64)) -> bool {
let (dev_a, ino_a): (u64, u64) = a;
let (dev_b, ino_b): (u64, u64) = b;
ino_a != 0 && dev_a == dev_b && ino_a == ino_b
}

/// Whether resolving both paths under the working directory answers the same absolute path.
pub(crate) fn io_same_resolved(path_a: &str, path_b: &str) -> bool {
match (rt::sys::fs::resolve(path_a).ok(), rt::sys::fs::resolve(path_b).ok()) {
(Some(a), Some(b)) => a == b,
_ => false,
}
}

/// Whether `path_a` and `path_b` name one file: by `dev`/`inode` (following symlinks via `Fs`)
/// when both exist, else by parent-directory inode + exact raw leaf bytes, else by UTF-8 `Fs.resolve`.
pub(crate) fn io_is_same_file_os(path_a: &OsPath, path_b: &OsPath) -> bool {
let ra = path_a.view_of();
let rb = path_b.view_of();
if ra.is_empty() || rb.is_empty() {
return ra.len() == rb.len();
}
if rt::bytes::eq(ra, rb) {
return true;
}
if let Some(id_a) = io_path_id_os(path_a) && let Some(id_b) = io_path_id_os(path_b) && io_same_id(id_a, id_b) {
return true;
}
let flavor: PathFlavor = rt::path::host_flavor();
if let Some(la) = path_a.file_name_in(flavor) && let Some(lb) = path_b.file_name_in(flavor) && rt::bytes::eq(la, lb) {
let dir_a: &[u8] = match path_a.parent_in(flavor) {
Some(d) if !d.is_empty() => d,
_ => &b"."[..],
};
let dir_b: &[u8] = match path_b.parent_in(flavor) {
Some(d) if !d.is_empty() => d,
_ => &b"."[..],
};
if let Some(da) = io_path_id_os(&rt::OsPath::from_bytes(dir_a)) && let Some(db) = io_path_id_os(&rt::OsPath::from_bytes(dir_b)) && io_same_id(da, db) {
return true;
}
}
if let Some(sa) = path_a.to_str().ok() && let Some(sb) = path_b.to_str().ok() {
return io_same_resolved(&sa, &sb);
}
false
}

/// Whether standard input shares the same file identity as `out_id`.
pub(crate) fn io_stdin_matches(out_id: Option<(u64, u64)>) -> bool {
(if let Some(stdin_id) = io_fd_id(0) && let Some(id) = out_id && io_same_id(stdin_id, id) { true } else { false })
}

/// Whether writing `out_path` would overwrite one of `files`.
pub(crate) fn io_output_overlaps_inputs_os(out_path: &OsPath, files: &Vec<OsPath>) -> bool {
if out_path.len() == 0 {
return false;
}
let out_id: Option<(u64, u64)> = io_path_id_os(out_path);
if files.is_empty() {
return io_stdin_matches(out_id);
}
for name in files.iter() {
let hit: bool = if name.is_dash() {
io_stdin_matches(out_id)
} else {
io_is_same_file_os(out_path, name)
};
if hit {
return true;
}
}
false
}

/// The total bytes of `files` when every one is a regular file, else `0`.
pub(crate) fn io_total_input_size(files: &Vec<OsPath>) -> u64 {
if files.is_empty() {
return 0;
}
let mut total: u64 = 0;
for i in 0..files.len() as u64 {
let name = &files[i as usize];
if name.is_dash() {
return 0;
}
let found: Option<Stat> = rt::sys::fs::stat_os(name).ok();
match found {
Some(st) => {
if !matches!(st.kind, FileKind::File) {
return 0;
}
if st.len > u64::MAX - total {
return 0;
}
total += st.len;
},
None => return 0,
}
}
total
}

/// Only small, sized regular inputs take this path. Terminate each one
/// separately, so an unterminated tail never consumes the next file.
pub(crate) fn io_read_files(files: &Vec<OsPath>, delim: u8, total: u64) -> Result<Bytes, SortFault> {
let mut buf = Bytes::with_capacity((total + files.len() as u64) as usize);
for name in files.iter() {
let before = buf.len() as u64;
let shown: Str = name.display_safe();
match rt::sys::fs::read_into_os(name, &mut buf) { Ok(()) => {}, Err(IoError { kind, .. }) => return Err(SortFault::Io(rt::text(&[&"hsort: cannot read: ", &shown, &": ", &kind]))), };
if buf.len() as u64 > before && buf[buf.len() - 1] != delim {
rt::push_byte(&mut buf, delim);
}
}
Ok(buf)
}
