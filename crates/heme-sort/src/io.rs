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

/// Outcome of probing a path with `Fs.stat_follow_os` for alias detection. Only confirmed
/// absence (`.NotFound` or `.NotDir`) yields `.Absent`; other errors yield `.Unknown` so
/// output/input overlap checks fail closed instead of treating an unreadable path as missing.
#[derive(Clone, Debug)]
pub(crate) enum StatProbe {
Present(Stat),
Absent,
Unknown,
}

/// Metadata of the file `path` refers to (following symlinks via `Fs.stat_follow_os`), honoring
/// the active `std.sys.Fs` provider (`SystemFs`, `MemFs`, `SimFs`, or decorator layers).
pub(crate) fn io_stat_follow_os(path: &OsPath) -> StatProbe {
match rt::sys::fs::stat_follow_os(path) {
Ok(st) => StatProbe::Present(st),
Err(e) => if matches!(e.kind, IoKind::NotFound | IoKind::NotDir) {
StatProbe::Absent
} else {
StatProbe::Unknown
},
}
}

/// Whether two `Stat` records may name one file, using the full `std.sys.Stat.file_id()` (including
/// `inode_hi` on ReFS). When either identity is unavailable (for example volumes lacking
/// `FileIdInfo`), two existing regular files are conservatively treated as overlapping so `-m -o`
/// stages through a temp file and `mmap` is skipped.
pub(crate) fn io_stats_may_alias(a: Stat, b: Stat) -> bool {
match (a.file_id(), b.file_id()) {
(Some(id_a), Some(id_b)) => id_a == id_b,
_ => matches!(a.kind, FileKind::File) && matches!(b.kind, FileKind::File),
}
}

/// Whether resolving both paths under the working directory answers the same absolute path.
pub(crate) fn io_same_resolved(path_a: &str, path_b: &str) -> bool {
match (rt::sys::fs::resolve(path_a).ok(), rt::sys::fs::resolve(path_b).ok()) {
(Some(a), Some(b)) => a == b,
_ => false,
}
}

/// Whether `path_a` and `path_b` may name one file: by `Stat.file_id()` (following symlinks via
/// `Fs`, conservative for regular files without a `FileId`) when both exist, else by
/// parent-directory `FileId` + exact raw leaf bytes, else by UTF-8 `Fs.resolve`.
pub(crate) fn same_file_with_stat_os(path_a: &OsPath, st_a_probe: &StatProbe, path_b: &OsPath) -> bool {
if rt::bytes::eq(path_a.view_of(), path_b.view_of()) {
return true;
}
if path_a.len() == 0 || path_b.len() == 0 {
return false;
}
match st_a_probe {
StatProbe::Absent => {},
StatProbe::Present(st_a) => match io_stat_follow_os(path_b) {
StatProbe::Present(st_b) => {
if let Some(id_a) = st_a.file_id() && let Some(id_b) = st_b.file_id() {
return id_a == id_b;
}
if io_stats_may_alias(*st_a, st_b) {
return true;
}
},
StatProbe::Unknown => if matches!(st_a.kind, FileKind::File) {
return true;
},
StatProbe::Absent => {},
},
StatProbe::Unknown => match io_stat_follow_os(path_b) {
StatProbe::Present(st_b) => if matches!(st_b.kind, FileKind::File) {
return true;
},
StatProbe::Unknown => return true,
StatProbe::Absent => {},
},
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
if let StatProbe::Present(da) = io_stat_follow_os(&rt::OsPath::from_bytes(dir_a)) && let StatProbe::Present(db) = io_stat_follow_os(&rt::OsPath::from_bytes(dir_b)) && let Some(id_a) = da.file_id() && let Some(id_b) = db.file_id() && id_a == id_b {
return true;
}
}
if let Some(sa) = path_a.to_str().ok() && let Some(sb) = path_b.to_str().ok() {
return io_same_resolved(&sa, &sb);
}
false
}

/// Whether standard input may refer to the same file as `out_st`. Because `std.sys.stdin_stat()`
/// collapses every `Fs.stat_fd(0)` error into `.None`, `.None` is treated like `StatProbe.Unknown`
/// so non-absence errors fail closed (matching `same_file_with_stat_os`).
pub(crate) fn io_stdin_matches(out_st: &StatProbe) -> bool {
if matches!(out_st, StatProbe::Absent) {
return false;
}
match (rt::sys::stdin_stat(), out_st.clone()) {
(Some(stdin_st), StatProbe::Present(st)) => io_stats_may_alias(stdin_st, st),
(Some(stdin_st), StatProbe::Unknown) => matches!(stdin_st.kind, FileKind::File),
(None, StatProbe::Present(st)) => matches!(st.kind, FileKind::File),
(None, StatProbe::Unknown) => true,
(_, StatProbe::Absent) => false,
}
}

/// Whether writing `out_path` may overwrite one of `files`.
pub(crate) fn io_output_overlaps_inputs_os(out_path: &OsPath, files: &Vec<OsPath>) -> bool {
if out_path.len() == 0 {
return false;
}
let out_st: StatProbe = io_stat_follow_os(out_path);
if files.is_empty() {
return io_stdin_matches(&out_st);
}
for name in files.iter() {
let hit: bool = if name.is_dash() {
io_stdin_matches(&out_st)
} else {
same_file_with_stat_os(out_path, &out_st, name)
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
