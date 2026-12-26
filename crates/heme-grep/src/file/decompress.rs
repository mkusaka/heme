//! Compression detection and streaming decompression for `bgrep -z`: gzip and zstd decode in
//! process through the pure-Blood codecs (zero forks), and bzip2 / xz / lz4 / compress fall back
//! to their system tool, with a clear error when a tool is absent. On POSIX the tool's stdout is a
//! pipe read in the same bounded steps as an in-process codec, so a tool-only archive of any
//! decoded size streams too. `DecompressStream` hands decoded bytes to its caller in bounded
//! chunks, so a huge compressed log never becomes one allocation.
use crate::*;

/// Bytes one input read or one bounded output step carries.
pub const STREAM_CHUNK: usize = 65_536;

/// The largest zstd window `-z` keeps as history: the reference `zstd` tool's default decode
/// limit (`ZSTD_WINDOWLOG_LIMIT_DEFAULT`, 2^27 = 128 MiB), which `rg -z` inherits by running that
/// tool. `std.compress.zstd`'s 8 MiB default would refuse every `zstd --long` or `--ultra -20..-22`
/// archive whose matches reach further back; a match past 128 MiB (`--long=28..31`) is still
/// refused, as the tool refuses it without `--memory`. History costs memory only when a frame
/// declares a window that large.
pub const ZSTD_MAX_WINDOW: usize = 134_217_728;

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

pub static GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

pub static BZIP2_MAGIC: [u8; 3] = [0x42, 0x5a, 0x68];

pub static XZ_MAGIC: [u8; 6] = [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00];

pub static LZ4_MAGIC: [u8; 4] = [0x04, 0x22, 0x4d, 0x18];

pub static ZSTD_MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

pub static COMPRESS_MAGIC: [u8; 2] = [0x1f, 0x9d];

pub fn starts_with_magic(head: &[u8], magic: &[u8]) -> bool {
    bytes::starts_with(head, magic)
}

/// Case-insensitive suffix match: `B.GZ` and `a.Gz` are as compressed as `a.gz`.
pub fn ends_with(path: &[u8], suffix: &str) -> bool {
    if path.len() < suffix.len() {
        return false;
    }
    bytes::eq_ignore_ascii_case(path, path.len() - suffix.len(), path.len(), suffix)
}

/// Reads a file's kind from its magic bytes first (what `rg -z` does), then from a well-known
/// suffix, then reports plain text.
pub fn detect_compression(head: &[u8], path: &[u8]) -> Compression {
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
    if head.len() >= 4
        && head[0] >= 0x50
        && head[0] <= 0x5f
        && head[1] == 0x2a
        && head[2] == 0x4d
        && head[3] == 0x18
    {
        let mut off: usize = 0;
        while off + 8 <= head.len()
            && head[off] >= 0x50
            && head[off] <= 0x5f
            && head[off + 1] == 0x2a
            && head[off + 2] == 0x4d
            && head[off + 3] == 0x18
        {
            let sz = head[off + 4] as usize
                | ((head[off + 5] as usize) << 8)
                | ((head[off + 6] as usize) << 16)
                | ((head[off + 7] as usize) << 24);
            let rem = head.len() - off - 8;
            if sz > rem {
                break;
            }
            off = off + 8 + sz;
        }
        let tail = &head[off..];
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

pub fn compression_from_suffix(path: &[u8]) -> Compression {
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
pub fn tool_name(kind: Compression) -> String {
    match kind {
        Compression::Bzip2 => "bzip2".to_string(),
        Compression::Xz => "xz".to_string(),
        Compression::Lz4 => "lz4".to_string(),
        Compression::Compress => "uncompress".to_string(),
        _ => String::new(),
    }
}

pub fn tool_flag(kind: Compression) -> String {
    match kind {
        Compression::Compress => "-c".to_string(),
        _ => "-dc".to_string(),
    }
}

/// The command a fallback kind runs on `path`: the tool's decompress-to-stdout flag, then `--` so a
/// name like `-f.bz2` or `--force.xz` is always an operand, never an option, then the path.
#[cfg(test)]
pub fn tool_command(kind: Compression, path: &str) -> sys::Command {
    let mut cmd = sys::command(&tool_name(kind));
    sys::arg(&mut cmd, &tool_flag(kind));
    sys::arg(&mut cmd, "--");
    sys::arg(&mut cmd, path);
    cmd
}

/// Runs the decompression tool on `path` and captures its stdout as exact bytes (a binary payload
/// stays byte-for-byte; no UTF-8 decoding stands in the way). A missing tool is `ToolMissing` (the
/// caller names it), a nonzero exit is `ToolFailed`, and more output than `max_out` is
/// `OutputTooLarge` — the read stops there and the tool is killed, so an oversized stream never
/// fills memory. `0` leaves the count uncapped up to the capture ceiling `std.sys` itself keeps.
#[cfg(test)]
pub fn decompress_tool(
    kind: Compression,
    path: &str,
    max_out: usize,
) -> Result<Vec<u8>, DecompressError> {
    let mut cmd = tool_command(kind, path);
    cmd.stderr = sys::Stream::Null;
    let output = match sys::run_bytes(&cmd, max_out) {
        Ok(v) => v,
        Err(sys::IoError { kind: io_kind, .. }) => match io_kind {
            sys::IoKind::NotFound => {
                return Err(DecompressError::ToolMissing);
            }
            _ => {
                return Err(DecompressError::ToolFailed);
            }
        },
    };
    if output.truncated {
        return Err(DecompressError::OutputTooLarge);
    }
    match output.status {
        sys::Exit::Code { code } => {
            if code != 0 {
                return Err(DecompressError::ToolFailed);
            }
        }
        _ => {
            return Err(DecompressError::ToolFailed);
        }
    }
    Ok(output.stdout)
}

/// The gzip error set folded into this module's one error type.
pub fn gz_push(
    s: &mut DecompressStream,
    chunk: &[u8],
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<(usize, usize), DecompressError> {
    Ok(match s.gz.push_bounded(chunk, budget, out) {
        Ok(v) => v,
        Err(compress::gzip::Error::BadMagic) => {
            return Err(DecompressError::BadMagic);
        }
        Err(compress::gzip::Error::Corrupt) => {
            return Err(DecompressError::Corrupt);
        }
        Err(compress::gzip::Error::Truncated) => {
            return Err(DecompressError::Truncated);
        }
        Err(compress::gzip::Error::ChecksumMismatch) => {
            return Err(DecompressError::ChecksumMismatch);
        }
        Err(compress::gzip::Error::OutputTooLarge) => {
            return Err(DecompressError::OutputTooLarge);
        }
    })
}

pub fn gz_finish_bounded(
    s: &mut DecompressStream,
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<usize, DecompressError> {
    Ok(match s.gz.finish_bounded(budget, out) {
        Ok(v) => v,
        Err(compress::gzip::Error::BadMagic) => {
            return Err(DecompressError::BadMagic);
        }
        Err(compress::gzip::Error::Corrupt) => {
            return Err(DecompressError::Corrupt);
        }
        Err(compress::gzip::Error::Truncated) => {
            return Err(DecompressError::Truncated);
        }
        Err(compress::gzip::Error::ChecksumMismatch) => {
            return Err(DecompressError::ChecksumMismatch);
        }
        Err(compress::gzip::Error::OutputTooLarge) => {
            return Err(DecompressError::OutputTooLarge);
        }
    })
}

pub fn zstd_to_decompress_err(e: compress::zstd::Error) -> DecompressError {
    match e {
        compress::zstd::Error::BadMagic => DecompressError::BadMagic,
        compress::zstd::Error::Corrupt => DecompressError::Corrupt,
        compress::zstd::Error::Truncated => DecompressError::Truncated,
        compress::zstd::Error::ChecksumMismatch => DecompressError::ChecksumMismatch,
        compress::zstd::Error::OutputTooLarge => DecompressError::OutputTooLarge,
        compress::zstd::Error::UnsupportedDict
        | compress::zstd::Error::DictMismatch
        | compress::zstd::Error::WindowTooLarge => DecompressError::Corrupt,
    }
}

pub fn zs_push(
    s: &mut DecompressStream,
    chunk: &[u8],
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<(usize, usize), DecompressError> {
    Ok(match s.zs.push_bounded(chunk, budget, out) {
        Ok(v) => v,
        Err(e) => {
            return Err(zstd_to_decompress_err(e));
        }
    })
}

pub fn zs_finish(s: &mut DecompressStream, out: &mut Vec<u8>) -> Result<usize, DecompressError> {
    let decoder = std::mem::take(&mut s.zs);
    s.zs = compress::zstd::Decoder::new();
    Ok(match decoder.finish(out) {
        Ok(v) => v,
        Err(e) => {
            return Err(zstd_to_decompress_err(e));
        }
    })
}

/// A tool-only format's decoder process on POSIX: the read end of its stdout pipe and its pid.
/// `pid == 0` means no process (an in-process codec, or a tool already reaped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolChild {
    pub pipe: i32,
    pub pid: i32,
}

pub fn no_tool() -> ToolChild {
    ToolChild { pipe: -1, pid: 0 }
}

/// A decompressing reader over a borrowed descriptor. gzip and zstd decode in process chunk by
/// chunk; bzip2/xz/lz4/compress stream their tool's stdout through a pipe on POSIX (Windows runs
/// the tool once and replays its captured output); plain files pass through. `next` appends at
/// most max_step decoded bytes to the caller's buffer and returns how many, or `.None` at the end.
/// A caller that stops before the end closes it with `zip_stream_close`.
#[derive()]
pub struct DecompressStream {
    pub kind: Compression,
    pub buffered: bool,
    pub fd: Option<os::BorrowedFd>,
    /// Compressed bytes already in memory (a piped stream), replayed `STREAM_CHUNK` at a time; a
    /// descriptor document leaves this empty and reads `fd` instead.
    pub mem: Vec<u8>,
    pub mem_at: usize,
    pub mem_src: bool,
    pub src: Vec<u8>,
    pub have: usize,
    pub at: usize,
    pub eof: bool,
    pub done: bool,
    pub tool: ToolChild,
    /// Bytes a streaming tool has produced, held against `max_out` (`0`: no cap).
    pub tool_out: usize,
    pub max_out: usize,
    pub gz: compress::gzip::Decoder,
    pub zs: compress::zstd::Decoder,
}

/// bgrep's own `max_out` reads `0` as "the caller named no cap"; `std.compress` has no such
/// sentinel (`0` is a hard zero-byte budget for every codec), so a zero becomes the widest legal
/// bound here, in the one place the streaming decoders are built. Tool capture keeps its own
/// meaning of `0`.
pub fn stream_cap(max_out: usize) -> usize {
    if max_out == 0 { usize::MAX } else { max_out }
}

pub fn zstd_options(max_out: usize) -> compress::zstd::DecodeOptions {
    compress::zstd::DecodeOptions {
        max_out: stream_cap(max_out),
        max_window: ZSTD_MAX_WINDOW,
    }
}

pub fn is_tool_kind(kind: Compression) -> bool {
    matches!(kind, Compression::Bzip2)
        || matches!(kind, Compression::Xz)
        || matches!(kind, Compression::Lz4)
        || matches!(kind, Compression::Compress)
}

/// The one constructor: a stream of `kind` that reads `fd` (if any) in `STREAM_CHUNK` steps.
pub fn new_stream(
    kind: Compression,
    fd: Option<os::BorrowedFd>,
    max_out: usize,
) -> DecompressStream {
    DecompressStream {
        kind,
        buffered: false,
        fd,
        mem: Vec::new(),
        mem_at: 0,
        mem_src: false,
        src: vec![0; STREAM_CHUNK],
        have: 0,
        at: 0,
        eof: false,
        done: false,
        tool: no_tool(),
        tool_out: 0,
        max_out,
        gz: compress::gzip::Decoder::with_options(compress::gzip::Options {
            max_out: stream_cap(max_out),
        }),
        zs: compress::zstd::Decoder::with_options(zstd_options(max_out)),
    }
}

/// A stream that replays a tool's whole captured output (Windows, which has no pipe handoff).
#[cfg(test)]
pub fn replay_stream(
    kind: Compression,
    fd: Option<os::BorrowedFd>,
    data: Vec<u8>,
    max_out: usize,
) -> DecompressStream {
    let mut s = new_stream(kind, fd, max_out);
    s.src = data;
    s.have = s.src.len();
    s.buffered = true;
    s.eof = true;
    s
}

/// A stream that reads a running tool's stdout pipe.
pub fn tool_stream(kind: Compression, child: ToolChild, max_out: usize) -> DecompressStream {
    let mut s = new_stream(kind, None, max_out);
    s.tool = child;
    s
}

/// A stream over a borrowed descriptor. gzip and zstd decode in process; bzip2/xz/lz4/compress
/// stream their tool with the same open file as its stdin (Windows: run once on `path` and
/// replay); plain files pass through.
pub fn stream_from_fd(
    fd: os::BorrowedFd,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, DecompressError> {
    let path_bytes = path.as_bytes().to_vec();
    let kind = detect_compression(head, &path_bytes[..]);
    if is_tool_kind(kind) {
        let child = { spawn_tool(kind, fd.raw_fd())? };
        return Ok(tool_stream(kind, child, max_out));
    }
    Ok(new_stream(kind, Some(fd), max_out))
}

/// A stream over compressed bytes already in memory (a pipe): gzip and zstd decode in process
/// from a 64 KiB cursor, a tool-only format writes its bytes to a private temporary file and
/// streams (Windows: replays) that tool's exact stdout, and plain bytes pass through.
pub fn stream_from_bytes(
    bytes: Vec<u8>,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, DecompressError> {
    let path_bytes = path.as_bytes().to_vec();
    let kind = detect_compression(head, &path_bytes[..]);
    if is_tool_kind(kind) {
        let child = stdin_tool_child(kind, &bytes)?;
        return Ok(tool_stream(kind, child, max_out));
    }
    let have = bytes.len();
    let mut s = new_stream(kind, None, max_out);
    s.mem = bytes;
    s.mem_src = have > 0;
    Ok(s)
}

/// Starts `kind`'s tool over an in-memory stream on POSIX: the bytes go to a private temporary
/// file, the tool gets that file as its stdin, and the directory is removed as soon as the tool
/// holds it (on success and failure), so nothing is left behind however the stream ends.
pub fn stdin_tool_child(kind: Compression, bytes: &[u8]) -> Result<ToolChild, DecompressError> {
    let dir = match os::temp_dir("/tmp", "hgrep-zip") {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return Err(DecompressError::ToolFailed);
        }
    };
    let path = path::join(&dir, "stdin");
    let _later = Defer(|| {
        let _removed = (|| -> Result<bool, sys::IoError> {
            sys::Fs::remove_tree(&dir)?;
            Ok(true)
        })()
        .unwrap_or(false);
    });
    let wrote = (|| -> Result<bool, sys::IoError> {
        sys::Fs::write(&path, bytes)?;
        Ok(true)
    })()
    .unwrap_or(false);
    if !wrote {
        return Err(DecompressError::ToolFailed);
    }
    let fd = match os::open(&path, os::O_RDONLY, 0) {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return Err(DecompressError::ToolFailed);
        }
    };

    Ok({ spawn_tool(kind, fd.borrow().raw_fd())? })
}

/// Runs `kind`'s tool over an in-memory stream on Windows: the bytes go to a private temporary file
/// (the tools read a path), the tool decodes that path exactly, and the directory is removed on
/// both success and failure.
#[cfg(test)]
pub fn stdin_tool_bytes(
    kind: Compression,
    bytes: &[u8],
    max_out: usize,
) -> Result<Vec<u8>, DecompressError> {
    // `"/tmp"` is std.os's portable sentinel, not a hardcoded POSIX path: on Windows the same
    // `std.os.temp_dir` call reads TEMP/TMP and creates the scratch folder there instead.
    let dir = match os::temp_dir("/tmp", "hgrep-zip") {
        Ok(v) => v,
        Err(os::Errno { .. }) => {
            return Err(DecompressError::ToolFailed);
        }
    };
    let path = path::join(&dir, "stdin");
    let _later = Defer(|| {
        let _removed = (|| -> Result<bool, sys::IoError> {
            sys::Fs::remove_tree(&dir)?;
            Ok(true)
        })()
        .unwrap_or(false);
    });
    let wrote = (|| -> Result<bool, sys::IoError> {
        sys::Fs::write(&path, bytes)?;
        Ok(true)
    })()
    .unwrap_or(false);
    if !wrote {
        return Err(DecompressError::ToolFailed);
    }
    decompress_tool(kind, &path, max_out)
}

/// Reads the next compressed block into `src`, resetting the cursor; `0` is end of stream. A
/// piped stream replays its in-memory bytes first; a descriptor document reads the descriptor.
pub fn refill(s: &mut DecompressStream) -> Result<usize, os::Errno> {
    if s.mem_src {
        let left = s.mem.len() - s.mem_at;
        if left == 0 {
            s.have = 0;
            s.at = 0;
            return Ok(0);
        }
        let n = STREAM_CHUNK.min(left);
        s.src[..n].copy_from_slice(&s.mem[s.mem_at..s.mem_at + n]);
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
        }
        Some(fd) => {
            let win = &mut s.src[..STREAM_CHUNK];
            let got = fd.read(win)?;
            s.have = got;
            s.at = 0;
            Ok(got)
        }
    }
}

/// Pass-through (plain files) or replay (fallback tool output) in bounded steps.
pub fn next_plain(
    s: &mut DecompressStream,
    out: &mut Vec<u8>,
    budget: usize,
) -> Result<Option<usize>, os::Errno> {
    loop {
        if s.at < s.have {
            let n = budget.min(s.have - s.at);
            out.extend_from_slice(&s.src[s.at..s.at + n]);
            s.at += n;
            return Ok(Some(n));
        }
        if s.buffered {
            s.done = true;
            return Ok(None);
        }
        if !s.eof {
            let got = refill(s)?;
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
}

/// Reads the tool's next stdout block into `src`; `0` is end of stream. A failed read ends the
/// tool and refuses the stream rather than passing a short read off as the whole output.
pub fn tool_read(s: &mut DecompressStream) -> Result<usize, DecompressError> {
    s.at = 0;
    s.have = 0;
    loop {
        let win = &mut s.src[..STREAM_CHUNK];
        let got: Option<i64> = match (|| -> Result<Option<i64>, os::Errno> {
            Ok(Some(os::Libc::read(s.tool.pipe, win)?))
        })() {
            Ok(v) => v,
            Err(os::Errno { code }) => {
                if code == os::EINTR {
                    None
                } else {
                    Some(-1)
                }
            }
        };
        match got {
            None => {
                continue;
            }
            Some(value) => {
                if value < 0 {
                    s.done = true;
                    let _ = tool_end(s, true);
                    return Err(DecompressError::ToolFailed);
                }
                s.have = value as usize;
                return Ok(s.have);
            }
        }
    }
}

/// Closes the tool's pipe and reaps it (after `SIGKILL` when `kill`: the caller stopped early or
/// the stream failed); answers whether it exited 0. Idempotent: a reaped tool answers `true`.
/// Windows never spawns one (`spawn_tool`), and the OS branch lets `prune_target_blocks` cut
/// the POSIX process calls from that target.
pub fn tool_end(s: &mut DecompressStream, kill: bool) -> bool {
    if s.tool.pipe >= 0 {
        sys::close_raw(s.tool.pipe);
        s.tool.pipe = -1;
    }
    if s.tool.pid == 0 {
        return true;
    }
    let pid = std::mem::take(&mut s.tool.pid);
    if kill {
        sys::kill(pid);
    }
    sys::wait(pid)
}

/// A streaming tool's stdout in bounded steps. The end of the pipe reaps the tool, and a nonzero
/// exit (a truncated or corrupt archive) is `ToolFailed` after the bytes it did decode, like a
/// late gzip checksum failure. More than `max_out` bytes stops the tool (`OutputTooLarge`).
pub fn next_tool(
    s: &mut DecompressStream,
    out: &mut Vec<u8>,
    budget: usize,
) -> Result<Option<usize>, DecompressError> {
    loop {
        if s.at < s.have {
            let n = budget.min(s.have - s.at);
            out.extend_from_slice(&s.src[s.at..s.at + n]);
            s.at += n;
            return Ok(Some(n));
        }
        let got = tool_read(s)?;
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
}

/// Ends a stream its caller stops reading early (`-m`, `-q`, a binary skip, an error): a
/// streaming tool is killed and reaped, so no decoder process outlives its search. Safe to call
/// on any stream, any number of times.
pub fn zip_stream_close(s: &mut DecompressStream) {
    s.done = true;
    let _ = tool_end(s, true);
}

/// Gives the held compressed bytes to the gzip decoder.
fn gz_push_held(
    s: &mut DecompressStream,
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<(usize, usize), DecompressError> {
    let src = std::mem::take(&mut s.src);
    let r = gz_push(s, &src[s.at..s.have], budget, out);
    s.src = src;
    r
}
/// Gives the held compressed bytes to the zstd decoder.
fn zs_push_held(
    s: &mut DecompressStream,
    budget: usize,
    out: &mut Vec<u8>,
) -> Result<(usize, usize), DecompressError> {
    let src = std::mem::take(&mut s.src);
    let r = zs_push(s, &src[s.at..s.have], budget, out);
    s.src = src;
    r
}

impl Drop for DecompressStream {
    fn drop(&mut self) {
        zip_stream_close(self);
    }
}

/// In-process gzip, one bounded step at a time. Every step first drains what the decoder already
/// staged, so a small step over a high-ratio stream never stacks a new 64 KiB chunk on top of
/// undrained input, and the end of the stream is reached under the same step cap (a trailing
/// block smaller than a 4 KiB block-header window used to be dropped instead).
pub fn next_gzip(
    s: &mut DecompressStream,
    out: &mut Vec<u8>,
    budget: usize,
) -> Result<Option<usize>, StreamError> {
    loop {
        let (_, staged) = gz_push(s, &[], budget, out)?;
        if staged > 0 {
            return Ok(Some(staged));
        }
        if s.at < s.have {
            let (used, made) = gz_push_held(s, budget, out)?;
            s.at += used;
            if made > 0 {
                return Ok(Some(made));
            }
            continue;
        }
        if s.eof {
            let fin = gz_finish_bounded(s, budget, out)?;
            if fin > 0 {
                return Ok(Some(fin));
            }
            if !s.gz.is_finished() {
                return Err(DecompressError::Truncated.into());
            }
            s.done = true;
            return Ok(None);
        }
        let got = refill(s)?;
        if got == 0 {
            s.eof = true;
            s.have = 0;
            s.at = 0;
        }
    }
}

/// In-process zstd, one bounded step at a time (handles concatenated and skippable frames). Like
/// gzip, a step drains staged output before it reads more input.
pub fn next_zstd(
    s: &mut DecompressStream,
    out: &mut Vec<u8>,
    budget: usize,
) -> Result<Option<usize>, StreamError> {
    loop {
        let (_, staged) = zs_push(s, &[], budget, out)?;
        if staged > 0 {
            return Ok(Some(staged));
        }
        if s.at < s.have {
            let (used, made) = zs_push_held(s, budget, out)?;
            s.at += used;
            if made > 0 {
                return Ok(Some(made));
            }
            continue;
        }
        if s.eof {
            let _total = zs_finish(s, out)?;
            s.done = true;
            return Ok(None);
        }
        let got = refill(s)?;
        if got == 0 {
            s.eof = true;
            s.have = 0;
            s.at = 0;
        }
    }
}

/// Appends up to max_step decoded bytes to `out` (`0` means a whole 64 KiB step) and returns how
/// many, or `.None` at the end of the stream. The descriptor and the buffer stay the caller's.
pub fn stream_next(
    s: &mut DecompressStream,
    out: &mut Vec<u8>,
    max_step: usize,
) -> Result<Option<usize>, StreamError> {
    if s.done {
        return Ok(None);
    }
    let budget: usize = if max_step == 0 {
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
        return Ok(next_tool(s, out, budget)?);
    }
    Ok(next_plain(s, out, budget)?)
}

/// Decodes the whole stream into `out`, honoring the lifetime cap the stream was opened with.
#[cfg(test)]
pub fn stream_read_all(s: &mut DecompressStream, out: &mut Vec<u8>) -> Result<usize, StreamError> {
    let mut total: usize = 0;
    while let Some(n) = stream_next(s, out, STREAM_CHUNK)? {
        total += n;
    }
    Ok(total)
}

/// Decodes an in-memory gzip or zstd buffer (magic detection decides), for callers that already
/// hold the bytes. Tool-only formats refuse with `ToolRequired`: their tool reads a path.
#[cfg(test)]
pub fn decompress_bytes(
    bytes: Vec<u8>,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<Vec<u8>, DecompressError> {
    let path_bytes = path.as_bytes().to_vec();
    let kind = detect_compression(head, &path_bytes[..]);
    if matches!(kind, Compression::Gzip) {
        return Ok(
            match compress::gzip::decompress(&bytes[..], stream_cap(max_out)) {
                Ok(v) => v,
                Err(compress::gzip::Error::BadMagic) => {
                    return Err(DecompressError::BadMagic);
                }
                Err(compress::gzip::Error::Corrupt) => {
                    return Err(DecompressError::Corrupt);
                }
                Err(compress::gzip::Error::Truncated) => {
                    return Err(DecompressError::Truncated);
                }
                Err(compress::gzip::Error::ChecksumMismatch) => {
                    return Err(DecompressError::ChecksumMismatch);
                }
                Err(compress::gzip::Error::OutputTooLarge) => {
                    return Err(DecompressError::OutputTooLarge);
                }
            },
        );
    }
    if matches!(kind, Compression::Zstd) {
        // The one-shot path stays bounded: bgrep's `0` (no caller cap) resolves to the default
        // 64 MiB budget here instead of becoming zstd's zero-byte cap.
        let limit: usize = if max_out == 0 {
            compress::zstd::DEFAULT_MAX_OUT
        } else {
            max_out
        };
        return Ok(match compress::zstd::decompress(&bytes[..], limit) {
            Ok(v) => v,
            Err(e) => {
                return Err(zstd_to_decompress_err(e));
            }
        });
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
    (ZIP_ERR_BASE..=ZIP_ERR_BASE + 8).contains(&code)
}

/// The message `fmt_errno_msg` prints for a code `zip_err_code` produced.
pub fn zip_err_message(code: i32) -> String {
    if code == ZIP_ERR_BASE {
        "not a valid compressed file".to_string()
    } else if code == ZIP_ERR_BASE + 1 {
        "invalid compressed data".to_string()
    } else if code == ZIP_ERR_BASE + 2 {
        "truncated compressed file".to_string()
    } else if code == ZIP_ERR_BASE + 3 {
        "compressed file checksum mismatch".to_string()
    } else if code == ZIP_ERR_BASE + 4 {
        "decompressed output exceeds the size cap".to_string()
    } else if code == ZIP_ERR_BASE + 5 {
        "the decompression tool is not installed".to_string()
    } else if code == ZIP_ERR_BASE + 6 {
        "the decompression tool failed".to_string()
    } else if code == ZIP_ERR_BASE + 7 {
        "this compressed input needs a file path".to_string()
    } else if code == ZIP_ERR_NOT_REGULAR {
        "not a regular file".to_string()
    } else {
        "could not decompress".to_string()
    }
}

/// A decode refusal folded into the walkers' `errno` channel, where `zip_err_message` renders it.
pub fn zip_errno(reason: DecompressError) -> os::Errno {
    os::Errno {
        code: zip_err_code(reason),
    }
}

/// Whether `-z` should route `path` to `search_compressed_path`: a case-insensitive compressed
/// suffix is the cheap hint, and otherwise `O_RDONLY | O_NONBLOCK` + `fstat` refuses non-regular
/// files (a suffix-less FIFO routes into `search_compressed_path`'s `ZIP_ERR_NOT_REGULAR` guard
/// instead of blocking forever) while regular files are sniffed for compression magic bytes.
pub fn zip_file_is_compressed(path: &[u8]) -> bool {
    if name_is_compressed(path) {
        return true;
    }
    let opened: Option<os::Fd> = (|| -> Result<Option<os::Fd>, os::Errno> {
        Ok(Some(open_bytes(path, os::O_RDONLY | os::O_NONBLOCK)?))
    })()
    .unwrap_or(None);
    match opened {
        None => false,
        Some(fd) => {
            let st = match fd.fstat() {
                Ok(v) => v,
                Err(os::Errno { .. }) => {
                    return true;
                }
            };
            if (sys::stat_mode(st) & 0xF000) != 0x8000 {
                return true;
            }
            let mut head = Vec::with_capacity(8);
            let got = match read_append(&fd, &mut head, 8, 8) {
                Ok(v) => v,
                Err(os::Errno { .. }) => {
                    return true;
                }
            };
            !matches!(detect_compression(&head[..got], path), Compression::None)
        }
    }
}

/// The walk variant of `zip_file_is_compressed`: the file opens through its directory handle, so
/// a walked `B.GZ` or extensionless archive decodes exactly like an explicit path.
pub fn zip_dir_file_is_compressed(
    dir: &os::DirFd,
    names: &[u8],
    off: usize,
    len: usize,
    shown: &[u8],
) -> bool {
    if name_is_compressed(shown) {
        return true;
    }
    let opened: Option<os::Fd> = (|| -> Result<Option<os::Fd>, os::Errno> {
        Ok(Some(dir.open_file_at_in(names, off, len)?))
    })()
    .unwrap_or(None);
    match opened {
        None => false,
        Some(fd) => {
            let mut head = Vec::with_capacity(8);
            let got = match read_append(&fd, &mut head, 8, 8) {
                Ok(v) => v,
                Err(os::Errno { .. }) => {
                    return true;
                }
            };
            !matches!(detect_compression(&head[..got], shown), Compression::None)
        }
    }
}

#[cfg(test)]
pub const F_DUPFD_CLOEXEC: i32 = libc::F_DUPFD_CLOEXEC;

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
pub fn spawn_tool(kind: Compression, raw: i32) -> Result<ToolChild, DecompressError> {
    // SAFETY: `raw` is the caller's open archive, and the duplicate gets its own owner.
    let input = unsafe { std::os::fd::BorrowedFd::borrow_raw(raw) };
    let input = input.try_clone_to_owned();
    let input = input.map_err(|_| DecompressError::ToolFailed)?;
    let mut tool = std::process::Command::new(tool_name(kind));
    tool.arg(tool_flag(kind))
        .stdin(input)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = tool.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => DecompressError::ToolMissing,
        _ => DecompressError::ToolFailed,
    })?;
    let Some(pipe) = child.stdout.take() else {
        return Err(DecompressError::ToolFailed);
    };
    // `tool_end` closes the pipe and waits for the child.
    Ok(ToolChild {
        pipe: std::os::fd::IntoRawFd::into_raw_fd(pipe),
        pid: child.id() as i32,
    })
}

/// Opens a `-z` stream over `fd`, folding every decoder refusal into the walkers' errno channel.
pub fn open_zip_stream_fd(
    fd: os::BorrowedFd,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, os::Errno> {
    Ok(match stream_from_fd(fd, head, path, max_out) {
        Ok(v) => v,
        Err(e) => {
            return Err(zip_errno(e));
        }
    })
}

/// A gzip/zstd/in-process stream for a walk worker: a tool-only format streams the exact stdout of
/// its tool (forked through the shareable `ProcSys`), and plain bytes pass through.
pub fn stream_from_fd_worker(
    fd: os::BorrowedFd,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, DecompressError> {
    let path_bytes = path.as_bytes().to_vec();
    let kind = detect_compression(head, &path_bytes[..]);
    if is_tool_kind(kind) {
        let child = spawn_tool(kind, fd.raw_fd())?;
        return Ok(tool_stream(kind, child, max_out));
    }
    Ok(new_stream(kind, Some(fd), max_out))
}

/// `open_zip_stream_fd` for a walk worker: the same errno channel, with `ProcSys` instead of the
/// full process layer.
pub fn open_zip_stream_fd_worker(
    fd: os::BorrowedFd,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, os::Errno> {
    Ok(match stream_from_fd_worker(fd, head, path, max_out) {
        Ok(v) => v,
        Err(e) => {
            return Err(zip_errno(e));
        }
    })
}

/// Opens a `-z` stream over in-memory compressed bytes (a pipe), with the same errno mapping.
pub fn open_zip_stream_bytes(
    bytes: Vec<u8>,
    head: &[u8],
    path: &str,
    max_out: usize,
) -> Result<DecompressStream, os::Errno> {
    Ok(match stream_from_bytes(bytes, head, path, max_out) {
        Ok(v) => v,
        Err(e) => {
            return Err(zip_errno(e));
        }
    })
}

/// Whether a path's *name* promises compression: the zero-I/O gate `-z` runs before it opens a
/// file, so a plain file pays one suffix compare and nothing else. The compare is case-insensitive
/// (`B.GZ` is gzip), and magic still decides — the head `detect_compression` reads selects codec.
pub fn name_is_compressed(name: &[u8]) -> bool {
    !matches!(compression_from_suffix(name), Compression::None)
}
