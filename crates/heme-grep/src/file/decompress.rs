//! `apps/bgrep/file/decompress.blood`.
use crate::*;

/// Bytes one input read or one bounded output step carries.
pub const STREAM_CHUNK: u64 = 65_536;

/// The largest zstd window `-z` keeps as history: the reference `zstd` tool's default decode
/// limit (`ZSTD_WINDOWLOG_LIMIT_DEFAULT`, 2^27 = 128 MiB), which `rg -z` inherits by running that
/// tool. `zstd`'s 8 MiB default would refuse every `zstd --long` or `--ultra -20..-22`
/// archive whose matches reach further back; a match past 128 MiB (`--long=28..31`) is still
/// refused, as the tool refuses it without `--memory`. History costs memory only when a frame
/// declares a window that large.
pub const ZSTD_MAX_WINDOW: u64 = 134_217_728;

/// What a file's leading bytes (or failing that, its name) say it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
None,
Gzip,
Zstd,
Bzip2,
Xz,
Lz4,
Compress,
}
rt::shown_piece!(Compression);
impl std::fmt::Display for Compression {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
Compression::None => f.write_str("Compression.None"),
Compression::Gzip => f.write_str("Compression.Gzip"),
Compression::Zstd => f.write_str("Compression.Zstd"),
Compression::Bzip2 => f.write_str("Compression.Bzip2"),
Compression::Xz => f.write_str("Compression.Xz"),
Compression::Lz4 => f.write_str("Compression.Lz4"),
Compression::Compress => f.write_str("Compression.Compress"),
}
}
}

/// Why decompression stopped. `ToolMissing` and `ToolFailed` name the fallback path (the caller
/// prints the tool's name); everything else is the codec's own refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecompressError {
BadMagic,
Corrupt,
Truncated,
ChecksumMismatch,
OutputTooLarge,
ToolMissing,
ToolFailed,
ToolRequired,
}
rt::shown_piece!(DecompressError);
impl std::fmt::Display for DecompressError {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
match self {
DecompressError::BadMagic => f.write_str("DecompressError.BadMagic"),
DecompressError::Corrupt => f.write_str("DecompressError.Corrupt"),
DecompressError::Truncated => f.write_str("DecompressError.Truncated"),
DecompressError::ChecksumMismatch => f.write_str("DecompressError.ChecksumMismatch"),
DecompressError::OutputTooLarge => f.write_str("DecompressError.OutputTooLarge"),
DecompressError::ToolMissing => f.write_str("DecompressError.ToolMissing"),
DecompressError::ToolFailed => f.write_str("DecompressError.ToolFailed"),
DecompressError::ToolRequired => f.write_str("DecompressError.ToolRequired"),
}
}
}

pub const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

pub const BZIP2_MAGIC: [u8; 3] = [0x42, 0x5a, 0x68];

pub const XZ_MAGIC: [u8; 6] = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00];

pub const LZ4_MAGIC: [u8; 4] = [0x04, 0x22, 0x4d, 0x18];

pub const ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

pub const COMPRESS_MAGIC: [u8; 2] = [0x1f, 0x9d];

pub(crate) fn starts_with_magic(head: &[u8], magic: &[u8]) -> bool {
head.starts_with(magic)
}

/// Case-insensitive suffix match: `B.GZ` and `a.Gz` are as compressed as `a.gz`.
pub(crate) fn ends_with(path: &[u8], suffix: &str) -> bool {
if path.len() < suffix.len() {
return false;
}
rt::bytes::eq_ignore_ascii_case(path, path.len() as u64 - suffix.len() as u64, path.len() as u64, suffix)
}

/// Reads a file's kind from its magic bytes first (what `rg -z` does), then from a well-known
/// suffix, then reports plain text.
pub(crate) fn detect_compression(head: &[u8], path: &[u8]) -> Compression {
if starts_with_magic(head, &GZIP_MAGIC) {
return Compression::Gzip;
}
if starts_with_magic(head, &ZSTD_MAGIC) {
return Compression::Zstd;
}
// Both Zstd (RFC 8878) and the LZ4 frame format share the skippable-frame magic range
// 0x184D2A50..=0x184D2A5F (little endian) followed by a 4-byte LE payload length. Walk past
// any complete skippable frames in `head` to inspect the following frame magic, falling back
// to an `.lz4` suffix before defaulting to Zstd when the skippable payload extends past `head`.
if head.len() >= 4 && head[0] >= 0x50 && head[0] <= 0x5f && head[1] == 0x2a && head[2] == 0x4d && head[3] == 0x18 {
let mut off: u64 = 0;
while off + 8 <= head.len() as u64 && head[off as usize] >= 0x50 && head[off as usize] <= 0x5f && head[(off + 1) as usize] == 0x2a && head[(off + 2) as usize] == 0x4d && head[(off + 3) as usize] == 0x18 {
let sz: u64 = head[(off + 4) as usize] as u64 | ((head[(off + 5) as usize] as u64) << 8u64) | ((head[(off + 6) as usize] as u64) << 16u64) | ((head[(off + 7) as usize] as u64) << 24u64);
let rem: u64 = head.len() as u64 - off - 8;
if sz > rem {
break;
}
off = off + 8 + sz;
}
let tail = &head[off as usize..head.len()];
if starts_with_magic(tail, &LZ4_MAGIC) {
return Compression::Lz4;
}
if starts_with_magic(tail, &ZSTD_MAGIC) {
return Compression::Zstd;
}
if matches!(compression_from_suffix(path), Compression::Lz4) {
return Compression::Lz4;
}
return Compression::Zstd;
}
if starts_with_magic(head, &BZIP2_MAGIC) {
return Compression::Bzip2;
}
if starts_with_magic(head, &XZ_MAGIC) {
return Compression::Xz;
}
if starts_with_magic(head, &LZ4_MAGIC) {
return Compression::Lz4;
}
if starts_with_magic(head, &COMPRESS_MAGIC) {
return Compression::Compress;
}
compression_from_suffix(path)
}

pub(crate) fn compression_from_suffix(path: &[u8]) -> Compression {
if ends_with(path, ".gz") || ends_with(path, ".tgz") {
return Compression::Gzip;
}
if ends_with(path, ".zst") || ends_with(path, ".zstd") {
return Compression::Zstd;
}
if ends_with(path, ".bz2") || ends_with(path, ".tbz2") {
return Compression::Bzip2;
}
if ends_with(path, ".xz") || ends_with(path, ".txz") {
return Compression::Xz;
}
if ends_with(path, ".lz4") {
return Compression::Lz4;
}
if path.len() >= 2 && path[path.len() - 2] == b'.' && path[path.len() - 1] == b'Z' {
return Compression::Compress;
}
Compression::None
}

/// The name a fallback tool is run by (`""` for the in-process kinds).
pub(crate) fn tool_name(kind: Compression) -> Str {
match kind {
Compression::Bzip2 => Str::lit("bzip2"),
Compression::Xz => Str::lit("xz"),
Compression::Lz4 => Str::lit("lz4"),
Compression::Compress => Str::lit("uncompress"),
_ => Str::new(),
}
}

pub(crate) fn tool_flag(kind: Compression) -> Str {
match kind {
Compression::Compress => Str::lit("-c"),
_ => Str::lit("-dc"),
}
}

/// The command a fallback kind runs on `path`: the tool's decompress-to-stdout flag, then `--` so a
/// name like `-f.bz2` or `--force.xz` is always an operand, never an option, then the path.
pub(crate) fn tool_command(kind: Compression, path: &str) -> Command {
let mut cmd: Command = rt::sys::command(&tool_name(kind));
rt::sys::arg(&mut cmd, &tool_flag(kind));
rt::sys::arg(&mut cmd, "--");
rt::sys::arg(&mut cmd, path);
cmd
}

/// Runs the decompression tool on `path` and captures its stdout as exact bytes (a binary payload
/// stays byte-for-byte; no UTF-8 decoding stands in the way). A missing tool is `ToolMissing` (the
/// caller names it), a nonzero exit is `ToolFailed`, and more output than `max_out` is
/// `OutputTooLarge` — the read stops there and the tool is killed, so an oversized stream never
/// fills memory. `0` leaves the count uncapped up to the capture ceiling `std.sys` itself keeps.
pub(crate) fn decompress_tool(kind: Compression, path: &str, max_out: u64) -> Result<Vec<u8>, DecompressError> {
let mut cmd: Command = tool_command(kind, path);
cmd.stderr = Stream::Null;
let output: BytesOutput = match rt::sys::run_bytes(&cmd, max_out) { Ok(v) => v, Err(IoError { kind: io_kind, .. }) => {
match io_kind {
IoKind::NotFound => return Err(DecompressError::ToolMissing),
_ => return Err(DecompressError::ToolFailed),
}
}, };
if output.truncated {
return Err(DecompressError::OutputTooLarge);
}
match output.status {
Exit::Code(code) => {
if code != 0 {
return Err(DecompressError::ToolFailed);
}
},
_ => return Err(DecompressError::ToolFailed),
}
Ok(output.stdout)
}

/// The gzip error set folded into this module's one error type.
pub(crate) fn gz_push(s: &mut DecompressStream, chunk: &[u8], budget: u64, out: &mut Vec<u8>) -> Result<(u64, u64), DecompressError> {
Ok(match s.gz.push_bounded(chunk, budget, out) { Ok(v) => v, Err(heme_compress::gzip::Error::BadMagic) => return Err(DecompressError::BadMagic), Err(heme_compress::gzip::Error::Corrupt) => return Err(DecompressError::Corrupt), Err(heme_compress::gzip::Error::Truncated) => return Err(DecompressError::Truncated), Err(heme_compress::gzip::Error::ChecksumMismatch) => return Err(DecompressError::ChecksumMismatch), Err(heme_compress::gzip::Error::OutputTooLarge) => return Err(DecompressError::OutputTooLarge), })
}

pub(crate) fn gz_finish_bounded(s: &mut DecompressStream, budget: u64, out: &mut Vec<u8>) -> Result<u64, DecompressError> {
Ok(match s.gz.finish_bounded(budget, out) { Ok(v) => v, Err(heme_compress::gzip::Error::BadMagic) => return Err(DecompressError::BadMagic), Err(heme_compress::gzip::Error::Corrupt) => return Err(DecompressError::Corrupt), Err(heme_compress::gzip::Error::Truncated) => return Err(DecompressError::Truncated), Err(heme_compress::gzip::Error::ChecksumMismatch) => return Err(DecompressError::ChecksumMismatch), Err(heme_compress::gzip::Error::OutputTooLarge) => return Err(DecompressError::OutputTooLarge), })
}

pub(crate) fn zstd_to_decompress_err(e: heme_compress::zstd::Error) -> DecompressError {
match e {
heme_compress::zstd::Error::BadMagic => DecompressError::BadMagic,
heme_compress::zstd::Error::Corrupt => DecompressError::Corrupt,
heme_compress::zstd::Error::Truncated => DecompressError::Truncated,
heme_compress::zstd::Error::ChecksumMismatch => DecompressError::ChecksumMismatch,
heme_compress::zstd::Error::OutputTooLarge => DecompressError::OutputTooLarge,
heme_compress::zstd::Error::UnsupportedDict | heme_compress::zstd::Error::DictMismatch | heme_compress::zstd::Error::WindowTooLarge => DecompressError::Corrupt,
}
}

pub(crate) fn zs_push(s: &mut DecompressStream, chunk: &[u8], budget: u64, out: &mut Vec<u8>) -> Result<(u64, u64), DecompressError> {
Ok(s.zs.push_bounded(chunk, budget, out).map_err(|e| zstd_to_decompress_err(e))?)
}

pub(crate) fn zs_finish(s: &mut DecompressStream, out: &mut Vec<u8>) -> Result<u64, DecompressError> {
let decoder: heme_compress::zstd::Decoder = std::mem::replace(&mut s.zs, heme_compress::zstd::Decoder::new());
Ok(decoder.finish(out).map_err(|e| zstd_to_decompress_err(e))?)
}

/// A tool-only format's decoder process on POSIX: the read end of its stdout pipe and its pid.
/// `pid == 0` means no process (an in-process codec, or a tool already reaped).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ToolChild {
pub(crate) pipe: i32,
pub(crate) pid: i32,
}

pub(crate) fn no_tool() -> ToolChild {
ToolChild { pipe: -1, pid: 0 }
}

/// A decompressing reader over a borrowed descriptor. gzip and zstd decode in process chunk by
/// chunk; bzip2/xz/lz4/compress stream their tool's stdout through a pipe on POSIX (Windows runs
/// the tool once and replays its captured output); plain files pass through. `next` appends at
/// most max_step decoded bytes to the caller's buffer and returns how many, or `.None` at the end.
/// A caller that stops before the end closes it with [[zip_stream_close]].
#[derive(Debug)]
pub struct DecompressStream {
pub(crate) kind: Compression,
pub(crate) buffered: bool,
pub(crate) fd: Option<BorrowedFd>,
/// Compressed bytes already in memory (a piped stream), replayed `STREAM_CHUNK` at a time; a
/// descriptor document leaves this empty and reads `fd` instead.
pub(crate) mem: Bytes,
pub(crate) mem_at: u64,
pub(crate) mem_src: bool,
pub(crate) src: Bytes,
pub(crate) have: u64,
pub(crate) at: u64,
pub(crate) eof: bool,
pub(crate) done: bool,
pub(crate) tool: ToolChild,
/// Bytes a streaming tool has produced, held against `max_out` (`0`: no cap).
pub(crate) tool_out: u64,
pub(crate) max_out: u64,
pub(crate) gz: heme_compress::gzip::Decoder,
pub(crate) zs: heme_compress::zstd::Decoder,
}

/// bgrep's own `max_out` reads `0` as "the caller named no cap"; `std.compress` has no such
/// sentinel (`0` is a hard zero-byte budget for every codec), so a zero becomes the widest legal
/// bound here, in the one place the streaming decoders are built. Tool capture keeps its own
/// meaning of `0`.
pub(crate) fn stream_cap(max_out: u64) -> u64 {
if max_out == 0 {
u64::MAX
} else {
max_out
}
}

pub(crate) fn zstd_options(max_out: u64) -> heme_compress::zstd::DecodeOptions {
heme_compress::zstd::DecodeOptions { max_out: stream_cap(max_out), max_window: ZSTD_MAX_WINDOW, reject_large_window: false }
}

pub(crate) fn is_tool_kind(kind: Compression) -> bool {
matches!(kind, Compression::Bzip2) || matches!(kind, Compression::Xz) || matches!(kind, Compression::Lz4) || matches!(kind, Compression::Compress)
}

/// The one constructor: a stream of `kind` that reads `fd` (if any) in `STREAM_CHUNK` steps.
pub(crate) fn new_stream(kind: Compression, fd: Option<BorrowedFd>, max_out: u64) -> DecompressStream {
DecompressStream { kind, buffered: false, fd, mem: Bytes::new(), mem_at: 0, mem_src: false, src: vec![0; STREAM_CHUNK as usize], have: 0, at: 0, eof: false, done: false, tool: no_tool(), tool_out: 0, max_out, gz: heme_compress::gzip::Decoder::with_options(heme_compress::gzip::Options { max_out: stream_cap(max_out) }), zs: heme_compress::zstd::Decoder::with_options(zstd_options(max_out)) }
}

/// A stream that replays a tool's whole captured output (Windows, which has no pipe handoff).
pub(crate) fn replay_stream(kind: Compression, fd: Option<BorrowedFd>, data: Vec<u8>, max_out: u64) -> DecompressStream {
let mut s: DecompressStream = new_stream(kind, fd, max_out);
s.src = data;
s.have = s.src.len() as u64;
s.buffered = true;
s.eof = true;
s
}

/// A stream that reads a running tool's stdout pipe.
pub(crate) fn tool_stream(kind: Compression, child: ToolChild, max_out: u64) -> DecompressStream {
let mut s: DecompressStream = new_stream(kind, None, max_out);
s.tool = child;
s
}

/// A stream over a borrowed descriptor. gzip and zstd decode in process; bzip2/xz/lz4/compress
/// stream their tool with the same open file as its stdin (Windows: run once on `path` and
/// replay); plain files pass through.
pub(crate) fn stream_from_fd(fd: BorrowedFd, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, DecompressError> {
let path_bytes: Vec<u8> = path.as_bytes().to_vec();
let kind: Compression = detect_compression(head, &path_bytes);
if is_tool_kind(kind) {
let child: ToolChild = spawn_tool(kind, fd.raw_fd())?;
return Ok(tool_stream(kind, child, max_out));
}
Ok(new_stream(kind, Some(fd), max_out))
}

/// A stream over compressed bytes already in memory (a pipe): gzip and zstd decode in process
/// from a 64 KiB cursor, a tool-only format writes its bytes to a private temporary file and
/// streams (Windows: replays) that tool's exact stdout, and plain bytes pass through.
pub(crate) fn stream_from_bytes(bytes: Bytes, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, DecompressError> {
let path_bytes: Vec<u8> = path.as_bytes().to_vec();
let kind: Compression = detect_compression(head, &path_bytes);
if is_tool_kind(kind) {
let child: ToolChild = stdin_tool_child(kind, &bytes)?;
return Ok(tool_stream(kind, child, max_out));
}
let have: u64 = bytes.len() as u64;
let mut s: DecompressStream = new_stream(kind, None, max_out);
s.mem = bytes;
s.mem_src = have > 0;
Ok(s)
}

/// Starts `kind`'s tool over an in-memory stream on POSIX: the bytes go to a private temporary
/// file, the tool gets that file as its stdin, and the directory is removed as soon as the tool
/// holds it (on success and failure), so nothing is left behind however the stream ends.
pub(crate) fn stdin_tool_child(kind: Compression, bytes: &Vec<u8>) -> Result<ToolChild, DecompressError> {
let dir: Str = match rt::os::temp_dir("/tmp", "bgrep-zip") { Ok(v) => v, Err(Errno { .. }) => return Err(DecompressError::ToolFailed), };
let path: Str = rt::path::join(&dir, "stdin");
let end_2__ = 'defer_2: {
let wrote: bool = match 'try_3: {
match rt::sys::fs::write(&path, bytes) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !wrote {
break 'defer_2 Err(DecompressError::ToolFailed);
}
let fd: Fd = match rt::os::open(&path, rt::os::O_RDONLY, 0) { Ok(v) => v, Err(Errno { .. }) => break 'defer_2 Err(DecompressError::ToolFailed), };
let end_4__ = {
spawn_tool(kind, fd.raw)
};
rt::os::close_quiet(fd);
end_4__
};
let _removed: bool = match 'try_5: {
match rt::sys::fs::remove_tree(&dir) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_2__
}

/// Runs `kind`'s tool over an in-memory stream on Windows: the bytes go to a private temporary file
/// (the tools read a path), the tool decodes that path exactly, and the directory is removed on
/// both success and failure.
pub(crate) fn stdin_tool_bytes(kind: Compression, bytes: &Vec<u8>, max_out: u64) -> Result<Vec<u8>, DecompressError> {
// `"/tmp"` is std.os's portable sentinel, not a hardcoded POSIX path: on Windows the same
// `std.os.temp_dir` call reads TEMP/TMP and creates the scratch folder there instead.
let dir: Str = match rt::os::temp_dir("/tmp", "bgrep-zip") { Ok(v) => v, Err(Errno { .. }) => return Err(DecompressError::ToolFailed), };
let path: Str = rt::path::join(&dir, "stdin");
let end_6__ = 'defer_6: {
let wrote: bool = match 'try_7: {
match rt::sys::fs::write(&path, bytes) { Ok(v) => v, Err(e) => break 'try_7 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !wrote {
break 'defer_6 Err(DecompressError::ToolFailed);
}
decompress_tool(kind, &path, max_out)
};
let _removed: bool = match 'try_8: {
match rt::sys::fs::remove_tree(&dir) { Ok(v) => v, Err(e) => break 'try_8 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
end_6__
}

/// Reads the next compressed block into `src`, resetting the cursor; `0` is end of stream. A
/// piped stream replays its in-memory bytes first; a descriptor document reads the descriptor.
pub(crate) fn refill(s: &mut DecompressStream) -> Result<u64, Errno> {
if s.mem_src {
let left: u64 = s.mem.len() as u64 - s.mem_at;
if left == 0 {
s.have = 0;
s.at = 0;
return Ok(0);
}
let n: u64 = STREAM_CHUNK.min(left);
let _win = &mut s.src[..STREAM_CHUNK as usize];
let from = &(&s.mem)[s.mem_at as usize..(s.mem_at + n) as usize];
for i in 0..n {
_win[i as usize] = from[i as usize];
}
s.mem_at += n;
s.have = n;
s.at = 0;
return Ok(n);
}
match s.fd {
None => {
s.have = 0;
s.at = 0;
Ok(0)
},
Some(fd) => {
let win = &mut s.src[..STREAM_CHUNK as usize];
let got: u64 = fd.read(win)?;
s.have = got;
s.at = 0;
Ok(got)
},
}
}

/// Pass-through (plain files) or replay (fallback tool output) in bounded steps.
pub(crate) fn next_plain(s: &mut DecompressStream, out: &mut Vec<u8>, budget: u64) -> Result<Option<u64>, Errno> {
while true {
if s.at < s.have {
let n: u64 = budget.min(s.have - s.at);
out.extend_from_slice(&(&s.src)[s.at as usize..(s.at + n) as usize]);
s.at += n;
return Ok(Some(n));
}
if s.buffered {
s.done = true;
return Ok(None);
}
if !s.eof {
let got: u64 = refill(s)?;
if got == 0 {
s.eof = true;
s.done = true;
return Ok(None);
}
continue;
}
s.done = true;
return Ok(None);
}
Ok(None)
}

/// Reads the tool's next stdout block into `src`; `0` is end of stream. A failed read ends the
/// tool and refuses the stream rather than passing a short read off as the whole output.
// Blood has the statement that is never reached, too.
#[allow(unreachable_code)]
pub(crate) fn tool_read(s: &mut DecompressStream) -> Result<u64, DecompressError> {
s.at = 0;
s.have = 0;
loop {
let win = &mut s.src[..STREAM_CHUNK as usize];
let got: Option<i64> = match 'try_12: {
Ok(Some(match rt::host::os::libc::read(s.tool.pipe, win) { Ok(v) => v, Err(e) => break 'try_12 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
None
} else {
Some(-1)
}, };
match got {
None => continue,
Some(value) => {
if value < 0 {
s.done = true;
let _ = tool_end(s, true);
return Err(DecompressError::ToolFailed);
}
s.have = value as u64;
return Ok(s.have);
},
}
}
Ok(0)
}

/// Closes the tool's pipe and reaps it (after `SIGKILL` when `kill`: the caller stopped early or
/// the stream failed); answers whether it exited 0. Idempotent: a reaped tool answers `true`.
/// Windows never spawns one ([[spawn_tool]]), and the OS branch lets `prune_target_blocks` cut
/// the POSIX process calls from that target.
pub(crate) fn tool_end(s: &mut DecompressStream, kill: bool) -> bool {
if s.tool.pipe >= 0 {
rt::sys::close_raw(s.tool.pipe);
s.tool.pipe = -1;
}
if s.tool.pid == 0 {
return true;
}
let pid: i32 = s.tool.pid;
s.tool.pid = 0;
{
if kill {
let _ = rt::host::sys::proc_sys::kill(pid, rt::sys::SIGKILL);
}
let mut status: SpawnStatus = SpawnStatus { value: 0 };
loop {
let reaped: bool = match 'try_14: {
let _ = match rt::host::sys::proc_sys::wait(pid, &mut status, 0) { Ok(v) => v, Err(e) => break 'try_14 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { code }) => if code == libc::EINTR {
false
} else {
return false;
}, };
if reaped {
break;
}
}
match rt::sys::wait_exit(status.value) {
Exit::Code(code) => code == 0,
_ => false,
}
}
}

/// A streaming tool's stdout in bounded steps. The end of the pipe reaps the tool, and a nonzero
/// exit (a truncated or corrupt archive) is `ToolFailed` after the bytes it did decode, like a
/// late gzip checksum failure. More than `max_out` bytes stops the tool (`OutputTooLarge`).
pub(crate) fn next_tool(s: &mut DecompressStream, out: &mut Vec<u8>, budget: u64) -> Result<Option<u64>, DecompressError> {
while true {
if s.at < s.have {
let n: u64 = budget.min(s.have - s.at);
out.extend_from_slice(&(&s.src)[s.at as usize..(s.at + n) as usize]);
s.at += n;
return Ok(Some(n));
}
let got: u64 = tool_read(s)?;
if got == 0 {
s.done = true;
if !tool_end(s, false) {
return Err(DecompressError::ToolFailed);
}
return Ok(None);
}
s.tool_out += got;
if s.max_out > 0 && s.tool_out > s.max_out {
s.done = true;
let _ = tool_end(s, true);
return Err(DecompressError::OutputTooLarge);
}
}
Ok(None)
}

/// Ends a stream its caller stops reading early (`-m`, `-q`, a binary skip, an error): a
/// streaming tool is killed and reaped, so no decoder process outlives its search. Safe to call
/// on any stream, any number of times.
pub fn zip_stream_close(s: &mut DecompressStream) {
s.done = true;
let _ = tool_end(s, true);
}

/// In-process gzip, one bounded step at a time. Every step first drains what the decoder already
/// staged, so a small step over a high-ratio stream never stacks a new 64 KiB chunk on top of
/// undrained input, and the end of the stream is reached under the same step cap (a trailing
/// block smaller than a 4 KiB block-header window used to be dropped instead).
pub(crate) fn next_gzip(s: &mut DecompressStream, out: &mut Vec<u8>, budget: u64) -> Result<Option<u64>, rt::OneOf2<DecompressError, Errno>> {
while true {
let (_, staged) = gz_push(s, &[], budget, out).map_err(rt::OneOf2::A)?;
if staged > 0 {
return Ok(Some(staged));
}
if s.at < s.have {
let src = std::mem::take(&mut s.src);
let pushed = gz_push(s, &src[s.at as usize..s.have as usize], budget, out);
s.src = src;
let (used, made) = pushed.map_err(rt::OneOf2::A)?;
s.at += used;
if made > 0 {
return Ok(Some(made));
}
continue;
}
if s.eof {
let fin: u64 = gz_finish_bounded(s, budget, out).map_err(rt::OneOf2::A)?;
if fin > 0 {
return Ok(Some(fin));
}
if !s.gz.is_finished() {
return Err(rt::OneOf2::A(DecompressError::Truncated));
}
s.done = true;
return Ok(None);
}
let got: u64 = refill(s).map_err(rt::OneOf2::B)?;
if got == 0 {
s.eof = true;
s.have = 0;
s.at = 0;
}
}
Ok(None)
}

/// In-process zstd, one bounded step at a time (handles concatenated and skippable frames). Like
/// gzip, a step drains staged output before it reads more input.
pub(crate) fn next_zstd(s: &mut DecompressStream, out: &mut Vec<u8>, budget: u64) -> Result<Option<u64>, rt::OneOf2<DecompressError, Errno>> {
while true {
let (_, staged) = zs_push(s, &[], budget, out).map_err(rt::OneOf2::A)?;
if staged > 0 {
return Ok(Some(staged));
}
if s.at < s.have {
let src = std::mem::take(&mut s.src);
let pushed = zs_push(s, &src[s.at as usize..s.have as usize], budget, out);
s.src = src;
let (used, made) = pushed.map_err(rt::OneOf2::A)?;
s.at += used;
if made > 0 {
return Ok(Some(made));
}
continue;
}
if s.eof {
let _total: u64 = zs_finish(s, out).map_err(rt::OneOf2::A)?;
s.done = true;
return Ok(None);
}
let got: u64 = refill(s).map_err(rt::OneOf2::B)?;
if got == 0 {
s.eof = true;
s.have = 0;
s.at = 0;
}
}
Ok(None)
}

/// Appends up to max_step decoded bytes to `out` (`0` means a whole 64 KiB step) and returns how
/// many, or `.None` at the end of the stream. The descriptor and the buffer stay the caller's.
pub(crate) fn stream_next(s: &mut DecompressStream, out: &mut Vec<u8>, max_step: u64) -> Result<Option<u64>, rt::OneOf2<DecompressError, Errno>> {
if s.done {
return Ok(None);
}
let budget: u64 = if max_step == 0 {
STREAM_CHUNK
} else {
max_step
};
if matches!(s.kind, Compression::Gzip) {
return next_gzip(s, out, budget);
}
if matches!(s.kind, Compression::Zstd) {
return next_zstd(s, out, budget);
}
if s.tool.pid != 0 || s.tool.pipe >= 0 {
return Ok(next_tool(s, out, budget).map_err(rt::OneOf2::A)?);
}
Ok(next_plain(s, out, budget).map_err(rt::OneOf2::B)?)
}

/// Decodes the whole stream into `out`, honoring the lifetime cap the stream was opened with.
pub(crate) fn stream_read_all(s: &mut DecompressStream, out: &mut Vec<u8>) -> Result<u64, rt::OneOf2<DecompressError, Errno>> {
let mut total: u64 = 0;
while true {
match stream_next(s, out, STREAM_CHUNK)? {
Some(n) => {
total += n;
},
None => break,
}
}
Ok(total)
}

/// Decodes an in-memory gzip or zstd buffer (magic detection decides), for callers that already
/// hold the bytes. Tool-only formats refuse with `ToolRequired`: their tool reads a path.
pub(crate) fn decompress_bytes(bytes: Vec<u8>, head: &[u8], path: &str, max_out: u64) -> Result<Vec<u8>, DecompressError> {
let path_bytes: Vec<u8> = path.as_bytes().to_vec();
let kind: Compression = detect_compression(head, &path_bytes);
if matches!(kind, Compression::Gzip) {
return Ok(match heme_compress::gzip::decompress(&bytes, stream_cap(max_out)) { Ok(v) => v, Err(heme_compress::gzip::Error::BadMagic) => return Err(DecompressError::BadMagic), Err(heme_compress::gzip::Error::Corrupt) => return Err(DecompressError::Corrupt), Err(heme_compress::gzip::Error::Truncated) => return Err(DecompressError::Truncated), Err(heme_compress::gzip::Error::ChecksumMismatch) => return Err(DecompressError::ChecksumMismatch), Err(heme_compress::gzip::Error::OutputTooLarge) => return Err(DecompressError::OutputTooLarge), });
}
if matches!(kind, Compression::Zstd) {
// The one-shot path stays bounded: bgrep's `0` (no caller cap) resolves to the default
// 64 MiB budget here instead of becoming zstd's zero-byte cap.
let limit: u64 = if max_out == 0 {
heme_compress::zstd::DEFAULT_MAX_OUT
} else {
max_out
};
return Ok(heme_compress::zstd::decompress(&bytes, limit).map_err(|e| zstd_to_decompress_err(e))?);
}
if matches!(kind, Compression::None) {
return Ok(bytes);
}
Err(DecompressError::ToolRequired)
}

/// Synthetic internal error codes for a `-z` refusal. Every explicit root, sequential walk and
/// parallel walk already carries an `errno` code to one formatter and one `had_error`, so a decode
/// failure travels that same path and reports (exit 2) identically everywhere.
pub const ZIP_ERR_BASE: i32 = 7000;

pub fn zip_err_code(reason: DecompressError) -> i32 {
match reason {
DecompressError::BadMagic => ZIP_ERR_BASE,
DecompressError::Corrupt => ZIP_ERR_BASE + 1,
DecompressError::Truncated => ZIP_ERR_BASE + 2,
DecompressError::ChecksumMismatch => ZIP_ERR_BASE + 3,
DecompressError::OutputTooLarge => ZIP_ERR_BASE + 4,
DecompressError::ToolMissing => ZIP_ERR_BASE + 5,
DecompressError::ToolFailed => ZIP_ERR_BASE + 6,
DecompressError::ToolRequired => ZIP_ERR_BASE + 7,
}
}

/// A `-z` root that is not a regular file (a FIFO, socket, or device): opening it must never block
/// and decoding it would never end, so it is refused like a decode failure.
pub const ZIP_ERR_NOT_REGULAR: i32 = ZIP_ERR_BASE + 8;

#[inline]
pub fn is_zip_err(code: i32) -> bool {
code >= ZIP_ERR_BASE && code <= ZIP_ERR_BASE + 8
}

/// The message `fmt_errno_msg` prints for a code [[zip_err_code]] produced.
pub fn zip_err_message(code: i32) -> Str {
if code == ZIP_ERR_BASE {
Str::lit("not a valid compressed file")
} else if code == ZIP_ERR_BASE + 1 {
Str::lit("invalid compressed data")
} else if code == ZIP_ERR_BASE + 2 {
Str::lit("truncated compressed file")
} else if code == ZIP_ERR_BASE + 3 {
Str::lit("compressed file checksum mismatch")
} else if code == ZIP_ERR_BASE + 4 {
Str::lit("decompressed output exceeds the size cap")
} else if code == ZIP_ERR_BASE + 5 {
Str::lit("the decompression tool is not installed")
} else if code == ZIP_ERR_BASE + 6 {
Str::lit("the decompression tool failed")
} else if code == ZIP_ERR_BASE + 7 {
Str::lit("this compressed input needs a file path")
} else if code == ZIP_ERR_NOT_REGULAR {
Str::lit("not a regular file")
} else {
Str::lit("could not decompress")
}
}

/// A decode refusal folded into the walkers' `errno` channel, where [[zip_err_message]] renders it.
pub(crate) fn zip_errno(reason: DecompressError) -> Errno {
Errno { code: zip_err_code(reason) }
}

/// Whether `-z` should route `path` to [[search_compressed_path]]: a case-insensitive compressed
/// suffix is the cheap hint, and otherwise `O_RDONLY | O_NONBLOCK` + `fstat` refuses non-regular
/// files (a suffix-less FIFO routes into [[search_compressed_path]]'s `ZIP_ERR_NOT_REGULAR` guard
/// instead of blocking forever) while regular files are sniffed for compression magic bytes.
pub fn zip_file_is_compressed(path: &[u8]) -> bool {
if name_is_compressed(path) {
return true;
}
let opened: Option<Fd> = open_bytes(path, rt::os::O_RDONLY | rt::os::O_NONBLOCK).ok();
match opened {
None => false,
Some(fd) => {
let end_19__ = 'defer_19: {
let st: CStat = match fd.fstat() { Ok(v) => v, Err(Errno { .. }) => break 'defer_19 true, };
if (rt::sys::stat_mode(st) & 0xF000) != 0x8000 {
break 'defer_19 true;
}
let mut head: Bytes = Bytes::with_capacity(8);
let got: u64 = match read_append(fd, &mut head, 8, 8) { Ok(v) => v, Err(Errno { .. }) => break 'defer_19 true, };
!matches!(detect_compression(&(&head)[..got as usize], path), Compression::None)
};
rt::os::close_quiet(fd);
end_19__
},
}
}

/// The walk variant of [[zip_file_is_compressed]]: the file opens through its directory handle, so
/// a walked `B.GZ` or extensionless archive decodes exactly like an explicit path.
pub fn zip_dir_file_is_compressed(dir: &DirFd, names: &Bytes, off: u64, len: u64, shown: &[u8]) -> bool {
if name_is_compressed(shown) {
return true;
}
let opened: Option<Fd> = dir.open_file_at_in(names, off, len).ok();
match opened {
None => false,
Some(fd) => {
let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
let mut head: Bytes = Bytes::with_capacity(8);
let got: u64 = match read_append(fd, &mut head, 8, 8) { Ok(v) => v, Err(Errno { .. }) => return true, };
!matches!(detect_compression(&(&head)[..got as usize], shown), Compression::None)
},
}
}

/// `fcntl`'s duplicate-above command with `FD_CLOEXEC` set (`F_DUPFD_CLOEXEC`).
pub(crate) const F_DUPFD_CLOEXEC: i32 = if cfg!(target_os = "linux") {
1030
} else {
67
};

/// A close-on-exec duplicate of `raw` numbered `>= 3`. The child's `dup2(dup, 0/1)` actions then
/// never self-dup (a Darwin self-`dup2` leaves `FD_CLOEXEC` set, so exec closed the descriptor)
/// and never collide with the `/dev/null` stderr open when the parent runs with stdin, stdout or
/// stderr closed. POSIX-only: Windows refuses (`ENOSYS`), and the branch keeps the foreign
/// `fcntl` off that target.
pub(crate) fn dup_above_stdio(raw: i32) -> Result<i32, Errno> {
rt::host::os::libc::fcntl(raw, F_DUPFD_CLOEXEC, 3)
}

/// [[dup_above_stdio]] for a descriptor this module owns: a pipe end below `3` moves up and the
/// original closes; one already above stdio stays.
pub(crate) fn lift_above_stdio(raw: i32) -> Result<i32, Errno> {
if raw >= 3 {
return Ok(raw);
}
let moved: i32 = dup_above_stdio(raw)?;
rt::sys::close_raw(raw);
Ok(moved)
}

/// Starts a tool-only format's tool on an open archive and returns its stdout pipe, unread. On
/// POSIX this only makes a pipe and spawns a child (`std.sys.ProcSys` is `shareable`), so an
/// explicit root, a scoped walk worker and stdin all use it. The archive is the tool's stdin
/// (`xz -dc`, `bzip2 -dc`, `lz4 -dc`, `uncompress -c` with no operand, as `rg -z` runs them),
/// so no `/dev/fd` or `/proc` path is needed and BSD `uncompress` never appends `.Z` to one; the
/// tool reads the file the caller already opened, never a display path. `raw` stays the
/// caller's: the child gets a fresh duplicate. Windows has no such handoff, so this refuses with
/// `ToolRequired` there (an explicit path or stdin decodes through `std.sys.run_bytes` instead).
/// The OS branch sits in this one function so `prune_target_blocks` cuts the foreign calls of
/// the other target before LLVM sees them.
pub(crate) fn spawn_tool(kind: Compression, raw: i32) -> Result<ToolChild, DecompressError> {
{
let input: i32 = match dup_above_stdio(raw) { Ok(v) => v, Err(Errno { .. }) => return Err(DecompressError::ToolFailed), };
let end_20__ = 'defer_20: {
let mut pair: PipePair = PipePair { read: -1, write: -1 };
let piped: bool = match 'try_21: {
if cfg!(target_os = "linux") {
let _rc: i32 = match rt::host::sys::proc_sys::pipe2(&mut pair, rt::os::O_CLOEXEC) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
} else {
let _rc: i32 = match rt::host::sys::proc_sys::pipe(&mut pair) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
match rt::sys::close_on_exec(pair.read) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
match rt::sys::close_on_exec(pair.write) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
}
pair.read = match lift_above_stdio(pair.read) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
pair.write = match lift_above_stdio(pair.write) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !piped {
if pair.read >= 0 {
rt::sys::close_raw(pair.read);
}
if pair.write >= 0 {
rt::sys::close_raw(pair.write);
}
break 'defer_20 Err(DecompressError::ToolFailed);
}
let mut actions: SpawnActions = SpawnActions { words: [0u64; 12] };
let init: i32 = rt::host::sys::proc_sys::actions_init(&mut actions);
if init != 0 {
rt::sys::close_raw(pair.read);
rt::sys::close_raw(pair.write);
break 'defer_20 Err(DecompressError::ToolFailed);
}
// Every source is `>= 3` and distinct from its target, so each dup clears close-on-exec and
// the stderr open cannot overwrite a descriptor a later action still reads.
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let in_dup: i32 = unsafe { rt::host::sys::proc_sys::actions_dup(&mut actions, input, 0) };
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let out_dup: i32 = unsafe { rt::host::sys::proc_sys::actions_dup(&mut actions, pair.write, 1) };
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let null_err: i32 = unsafe { rt::host::sys::proc_sys::actions_open(&mut actions, 2, "/dev/null", rt::os::O_WRONLY, 0) };
let actions_rc: i32 = if in_dup != 0 {
in_dup
} else if out_dup != 0 {
out_dup
} else {
null_err
};
if actions_rc != 0 {
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(&mut actions) };
rt::sys::close_raw(pair.read);
rt::sys::close_raw(pair.write);
break 'defer_20 Err(DecompressError::ToolFailed);
}
let mut argv: Vec<Str> = Vec::with_capacity(2);
argv.push(tool_name(kind).clone());
argv.push(tool_flag(kind).clone());
let envp: Vec<Str> = rt::sys::inherited_env();
// Darwin lacks atomic pipe2(O_CLOEXEC), so concurrent -z workers can race a sibling spawn
// between pipe() and close_on_exec(): POSIX_SPAWN_CLOEXEC_DEFAULT (0x4000) closes every
// non-file-action FD in the child atomically inside posix_spawnp.
let mut darwin_attrs: SpawnAttrs = SpawnAttrs { words: [0u64; 48] };
let mut has_attrs: bool = false;
if cfg!(target_os = "macos") {
if rt::host::sys::proc_sys::attrs_init(&mut darwin_attrs) != 0 {
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(&mut actions) };
rt::sys::close_raw(pair.read);
rt::sys::close_raw(pair.write);
break 'defer_20 Err(DecompressError::ToolFailed);
}
// SAFETY: `darwin_attrs` was filled by `attrs_init` above and is not destroyed yet.
if unsafe { rt::host::sys::proc_sys::attrs_flags(&mut darwin_attrs, 0x4000) } != 0 {
// SAFETY: `darwin_attrs` was filled by `attrs_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::attrs_destroy(&mut darwin_attrs) };
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(&mut actions) };
rt::sys::close_raw(pair.read);
rt::sys::close_raw(pair.write);
break 'defer_20 Err(DecompressError::ToolFailed);
}
has_attrs = true;
}
let attrs_opt: Option<SpawnAttrs> = if has_attrs {
Some(darwin_attrs)
} else {
None
};
let acts: Option<SpawnActions> = Some(actions);
let mut pid: SpawnPid = SpawnPid { value: 0 };
// SAFETY: `acts` and `attrs_opt` were filled above, and both are destroyed only after this call.
let spawned: i32 = match unsafe { rt::host::sys::proc_sys::spawn_attrs(&mut pid, &tool_name(kind), acts, attrs_opt, &argv, &envp) } { Ok(v) => v, Err(Errno { code }) => code, };
if has_attrs {
// SAFETY: `darwin_attrs` was filled by `attrs_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::attrs_destroy(&mut darwin_attrs) };
}
// SAFETY: `actions` was filled by `actions_init` above and is not destroyed yet.
let _ = unsafe { rt::host::sys::proc_sys::actions_destroy(&mut actions) };
rt::sys::close_raw(pair.write);
if spawned != 0 {
rt::sys::close_raw(pair.read);
if spawned == libc::ENOENT {
break 'defer_20 Err(DecompressError::ToolMissing);
}
break 'defer_20 Err(DecompressError::ToolFailed);
}
Ok(ToolChild { pipe: pair.read, pid: pid.value })
};
rt::sys::close_raw(input);
end_20__
}
}

/// Opens a `-z` stream over `fd`, folding every decoder refusal into the walkers' errno channel.
pub fn open_zip_stream_fd(fd: BorrowedFd, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, Errno> {
Ok(stream_from_fd(fd, head, path, max_out).map_err(|e| zip_errno(e))?)
}

/// A gzip/zstd/in-process stream for a walk worker: a tool-only format streams the exact stdout of
/// its tool (forked through the shareable `ProcSys`), and plain bytes pass through.
pub(crate) fn stream_from_fd_worker(fd: BorrowedFd, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, DecompressError> {
let path_bytes: Vec<u8> = path.as_bytes().to_vec();
let kind: Compression = detect_compression(head, &path_bytes);
if is_tool_kind(kind) {
let child: ToolChild = spawn_tool(kind, fd.raw_fd())?;
return Ok(tool_stream(kind, child, max_out));
}
Ok(new_stream(kind, Some(fd), max_out))
}

/// [[open_zip_stream_fd]] for a walk worker: the same errno channel, with `ProcSys` instead of the
/// full process layer.
pub fn open_zip_stream_fd_worker(fd: BorrowedFd, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, Errno> {
Ok(stream_from_fd_worker(fd, head, path, max_out).map_err(|e| zip_errno(e))?)
}

/// Opens a `-z` stream over in-memory compressed bytes (a pipe), with the same errno mapping.
pub fn open_zip_stream_bytes(bytes: Bytes, head: &[u8], path: &str, max_out: u64) -> Result<DecompressStream, Errno> {
Ok(stream_from_bytes(bytes, head, path, max_out).map_err(|e| zip_errno(e))?)
}

/// Whether a path's *name* promises compression: the zero-I/O gate `-z` runs before it opens a
/// file, so a plain file pays one suffix compare and nothing else. The compare is case-insensitive
/// (`B.GZ` is gzip), and magic still decides — the head [[detect_compression]] reads selects codec.
pub fn name_is_compressed(name: &[u8]) -> bool {
!matches!(compression_from_suffix(name), Compression::None)
}
