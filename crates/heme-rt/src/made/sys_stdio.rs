//! Translated from `std.sys.stdio`.
pub use crate::made::sys_stdio_capture_control as capture_control;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/test/layers.blood
/// A `std.sys.Stdio` whose writes fail `BrokenPipe` (`EPIPE`), the answer a real stdout
/// gives once the reader closed it: the layer that proves a caller handles SIGPIPE and EPIPE
/// without ending the process. Reads are end of input and no descriptor is a terminal.
pub struct BrokenPipe;
impl BrokenPipe {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        STDIO.provide(layer)
    }
}
impl Stdio for BrokenPipe {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Err(rt::sys::io_of(libc::EPIPE, "<stdout>"))
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        Ok(0)
    }
}

// std/test/layers.blood
/// A `std.sys.Stdio` kept in memory: `std.sys.Stdio.Capture.feed` seeds standard input,
/// `Stdio.write_out` and `Stdio.eprintln` append to stdout and stderr, and
/// `std.sys.Stdio.Capture.stdout_text` reads the bytes a test checks. Provide
/// `std.sys.Stdio.Capture` alone — each `provide` creates fresh state shared by `std.sys.Stdio`
/// and `std.sys.Stdio.CaptureControl` behind one mutex, so a worker may write while the test reads.
/// For custom readers or fault injection, provide `std.sys.Stdio.Capture` on the outside and a
/// narrower `std.sys.Stdio` wrapper forwarding `needs { std.sys.Stdio }` inside it.
pub struct Capture {
    state: std::sync::Arc<rt::sync::Mutex<StdioCaptureState>>,
}
impl Capture {
    pub fn provide() -> (rt::service::Provided, rt::service::Provided) {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(rt::test::stdio_capture_empty()));
        let layer = std::sync::Arc::new(Self { state });
        let guard_0 = STDIO.provide(layer.clone());
        let guard_1 = CAPTURE_CONTROL.provide(layer);
        (guard_1, guard_0)
    }
}
impl Stdio for Capture {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        Ok(rt::test::stdio_capture_read_in(&self.state, into))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::test::stdio_capture_write_out(&self.state, bytes);
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::test::stdio_capture_write_err_bytes(&self.state, bytes);
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        rt::test::stdio_capture_eprintln(&self.state, s);
    }
    fn is_tty(&self, fd: i32) -> bool {
        rt::test::stdio_capture_is_tty(&self.state, fd)
    }
    fn read_in_max(&self, into: &mut Bytes, max_bytes: u64) -> Result<u64, IoError> {
        if max_bytes == 0 {
            return Ok(0);
        }
        let cap: u64 = if max_bytes > rt::sys::READ_SPARE {
            rt::sys::READ_SPARE
        } else {
            max_bytes
        };
        Ok(rt::test::stdio_capture_read_in_max(&self.state, into, cap))
    }
}
impl CaptureControl for Capture {
    fn feed(&self, bytes: &[u8]) {
        rt::test::stdio_capture_feed(&self.state, bytes);
    }
    fn feed_text(&self, s: &str) {
        rt::test::stdio_capture_feed_text(&self.state, s);
    }
    fn set_tty(&self, on: bool) {
        rt::test::stdio_capture_set_tty(&self.state, on);
    }
    fn stdout_bytes(&self) -> Vec<u8> {
        rt::test::stdio_capture_stdout_bytes(&self.state)
    }
    fn stderr_bytes(&self) -> Vec<u8> {
        rt::test::stdio_capture_stderr_bytes(&self.state)
    }
    fn stdout_text(&self) -> Result<Str, Malformed> {
        rt::test::mem_bytes_text(&rt::test::stdio_capture_stdout_bytes(&self.state))
    }
    fn stderr_text(&self) -> Result<Str, Malformed> {
        rt::test::mem_bytes_text(&rt::test::stdio_capture_stderr_bytes(&self.state))
    }
    fn stdin_left(&self) -> u64 {
        rt::test::stdio_capture_stdin_left(&self.state)
    }
    fn clear_stdout(&self) {
        rt::test::stdio_capture_clear_stdout(&self.state);
    }
    fn clear_stderr(&self) {
        rt::test::stdio_capture_clear_stderr(&self.state);
    }
}

// std/test/layers.blood
/// A `std.sys.Stdio` whose stdout writes fail with the disk-full errno (`ENOSPC`, reported as
/// `IoKind.Other { code: 28 }`) while standard error still works: the layer that proves a
/// caller reports a full output instead of retrying or crashing. Reads are end of input and no
/// descriptor is a terminal.
pub struct Full;
impl Full {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        STDIO.provide(layer)
    }
}
impl Stdio for Full {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Err(rt::sys::io_of(libc::ENOSPC, "<stdout>"))
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    /// Standard error is a different descriptor, so it still accepts every line.
    fn eprintln(&self, s: &str) {
        let _ = s;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        Ok(0)
    }
}

// std/test/layers.blood
/// The `std.sys.Stdio` a command sees when its output is not what a test checks: every read is
/// end of input, every write is discarded, and no descriptor is a terminal.
pub struct Null;
impl Null {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        STDIO.provide(layer)
    }
}
impl Stdio for Null {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        let _ = into;
        Ok(0)
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        Ok(0)
    }
}

// std/sys/host.blood
/// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
/// of input. A failure names `"<stdin>"`.
pub fn read_in(into: &mut Bytes) -> Result<u64, IoError> {
    match STDIO.active() {
        Some(layer) => layer.read_in(into),
        None => SystemStdio.read_in(into),
    }
}
/// Writes all of `bytes` to standard output. A failure names `"<stdout>"`.
pub fn write_out(bytes: &[u8]) -> Result<(), IoError> {
    match STDIO.active() {
        Some(layer) => layer.write_out(bytes),
        None => SystemStdio.write_out(bytes),
    }
}
/// Receives a zero cursor and records the accepted prefix even on failure. The default
/// can only record a successful whole write.
pub fn write_out_progress(bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
    match STDIO.active() {
        Some(layer) => layer.write_out_progress(bytes, written),
        None => {
            rt::service::no_layer();
            SystemStdio.write_out_progress(bytes, written)
        }
    }
}
/// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
pub fn write_err_bytes(bytes: &[u8]) -> Result<(), IoError> {
    match STDIO.active() {
        Some(layer) => layer.write_err_bytes(bytes),
        None => SystemStdio.write_err_bytes(bytes),
    }
}
/// Writes `s` and a newline to standard error in one write; a failed write is dropped.
pub fn eprintln(s: &str) {
    match STDIO.active() {
        Some(layer) => layer.eprintln(s),
        None => SystemStdio.eprintln(s),
    }
}
/// Whether descriptor `fd` (`0` stdin, `1` stdout, `2` stderr) refers to a terminal (`isatty(3)`).
pub fn is_tty(fd: i32) -> bool {
    match STDIO.active() {
        Some(layer) => layer.is_tty(fd),
        None => SystemStdio.is_tty(fd),
    }
}
/// Reads once from standard input onto the end of `into`, appending at most `max_bytes` bytes
/// even when `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately
/// without reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap
/// from end of input). On [[std.sys.SystemStdio]] for POSIX/WASM, the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reuses existing spare capacity without allocating when it already covers the
/// request, retries `EINTR`, and leaves `into`'s length and existing bytes unchanged on EOF or
/// error (capacity may have grown). On Windows, redirected handles request at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes (delivering partial bytes on `ERROR_MORE_DATA`
/// and avoiding zero-filling large spare tails); interactive consoles decode UTF-16 via
/// `ReadConsoleW` under a dedicated console lock, fetching at most `(max_bytes - 1) / 3` code
/// units (plus 1 trailing low surrogate when needed) for `max_bytes >= 4` and reading at the
/// granularity of one Unicode scalar for `1 <= max_bytes <= 3` while buffering the remaining
/// `0..=3` UTF-8 bytes in a per-process spill slot keyed by the console handle so subsequent
/// `read_in` or `read_in_max` calls never lose bytes or exceed `max_bytes`. A failure names
/// `"<stdin>"`. Layers that do not override this op fail `std.os.ENOTSUP` naming `"<stdin>"`
/// (even when `max_bytes == 0`) rather than calling [[std.sys.Stdio.read_in]] and truncating,
/// which would discard unread bytes from a non-seekable stream.
pub fn read_in_max(_into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
    match STDIO.active() {
        Some(layer) => layer.read_in_max(_into, _max_bytes),
        None => {
            rt::service::no_layer();
            SystemStdio.read_in_max(_into, _max_bytes)
        }
    }
}
/// Writes all of `bytes` to standard output without letting a closed stdout pipe kill the
/// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
///
/// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS,
/// and any failure names `"<stdout>"`. Linux blocks `SIGPIPE` on only the calling thread via
/// `pthread_sigmask` around the write to descriptor `1`, drains a resulting broken-pipe signal
/// via zero-timeout `sigtimedwait` (preserving a `SIGPIPE` that was already blocked and
/// pending on entry), and unblocks `SIGPIPE` only if it started unblocked and draining
/// succeeded; macOS acquires a process-wide refcounted `F_SETNOSIGPIPE` guard on stdout's
/// open file description (fd `1`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
/// releasing the lock before writing and restoring `0` when the last concurrent caller exits
/// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
/// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
/// and fd `2` in separate refcount slots, this assumes fd `1` is not concurrently swapped via
/// `dup2` and does not share an open file description with fd `2` (such as `2>&1`), where the
/// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
/// is still in flight.
///
/// Layers inheriting the default body (neither overriding this op nor forwarding it with `..`)
/// delegate directly to [[std.sys.Stdio.write_out]]: the default body performs no descriptor
/// `1` or signal-mask operations of its own and propagates any `IoError` from `write_out`
/// unchanged. Forwarding wrappers using `..` without overriding this op forward it to the
/// captured `Stdio` provider, bypassing any `write_out` override on the wrapper.
pub fn write_out_no_sigpipe(bytes: &[u8]) -> Result<(), IoError> {
    match STDIO.active() {
        Some(layer) => layer.write_out_no_sigpipe(bytes),
        None => {
            rt::service::no_layer();
            SystemStdio.write_out_no_sigpipe(bytes)
        }
    }
}
/// Writes all of `bytes` to standard error without letting a closed stderr pipe kill the
/// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
///
/// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS;
/// Linux blocks `SIGPIPE` on only the calling thread via `pthread_sigmask` around the write
/// to descriptor `2`, drains a resulting broken-pipe signal via zero-timeout `sigtimedwait`
/// (preserving a `SIGPIPE` that was already blocked and pending on entry), and unblocks
/// `SIGPIPE` only if it started unblocked and draining succeeded; macOS acquires a
/// process-wide refcounted `F_SETNOSIGPIPE` guard on stderr's
/// open file description (fd `2`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
/// releasing the lock before writing and restoring `0` when the last concurrent caller exits
/// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
/// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
/// and fd `2` in separate refcount slots, this assumes fd `2` is not concurrently swapped via
/// `dup2` and does not share an open file description with fd `1` (such as `2>&1`), where the
/// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
/// is still in flight.
///
/// Layers that do not override this op delegate to [[std.sys.Stdio.write_err_bytes]] without
/// touching descriptor `2` or the thread's signal mask. A failure names `"<stderr>"`.
pub fn write_err_bytes_no_sigpipe(bytes: &[u8]) -> Result<(), IoError> {
    match STDIO.active() {
        Some(layer) => layer.write_err_bytes_no_sigpipe(bytes),
        None => {
            rt::service::no_layer();
            SystemStdio.write_err_bytes_no_sigpipe(bytes)
        }
    }
}

// std/sys/host.blood
/// Reads standard input to its end into one `Bytes`, failing `Invalid` naming `"<stdin>"` once
/// more than `cap` bytes are available.
///
/// Calls [[std.sys.Stdio.read_in_max]] so both storage growth and bytes consumed before refusal
/// stay bounded: the returned buffer starts at `min(cap, std.sys.READ_SPARE)` bytes and grows
/// geometrically without exceeding `cap` in retained capacity (allocating a fresh `cap`-byte
/// buffer on the final clamped step when doubling would exceed `cap`, so retained capacity is at
/// most `cap` plus the separate 1-byte probe buffer, while the transient peak during that final
/// copy briefly holds both the old buffer and the new `cap`-byte buffer — approaching `2 * cap`
/// bytes before allocator rounding, as on a copying `realloc`). Once `cap` bytes have been read a
/// separate 1-byte probe reads at most 1 additional byte to distinguish exact-cap EOF from
/// overflow, leaving every byte past `cap + 1` unread on the stream. `cap == 0` probes 1 byte and
/// returns an empty zero-capacity `Bytes` on EOF; `std.u64.MAX` reads to EOF without overflow or
/// huge upfront allocation. Layers that do not override `read_in_max` fail `std.os.ENOTSUP`
/// naming `"<stdin>"`.
pub fn read_all_bytes(cap: u64) -> Result<Bytes, IoError> {
    let init_cap: u64 = if cap < rt::sys::READ_SPARE {
        cap
    } else {
        rt::sys::READ_SPARE
    };
    let mut bytes: Bytes = if init_cap == 0 {
        Bytes::new()
    } else {
        Bytes::with_capacity(init_cap as usize)
    };
    loop {
        let len: u64 = bytes.len() as u64;
        if len > cap {
            return Err(rt::sys::io(IoKind::Invalid, "<stdin>"));
        }
        if len == cap {
            let mut probe: Bytes = Bytes::with_capacity(1);
            let extra: u64 = rt::sys::stdio::read_in_max(&mut probe, 1)?;
            if extra > 0 || !probe.is_empty() {
                return Err(rt::sys::io(IoKind::Invalid, "<stdin>"));
            }
            break;
        }
        let rem: u64 = cap - len;
        let cur: u64 = bytes.capacity() as u64;
        let spare_now: u64 = cur - len;
        let min_step: u64 = if rem < 4 { rem } else { 4 };
        if spare_now == 0 || (spare_now < min_step && cur < cap) {
            let doubled: u64 = if cur >= 9_223_372_036_854_775_808 {
                u64::MAX
            } else if cur == 0 {
                rt::sys::READ_SPARE
            } else {
                cur * 2
            };
            if doubled > cap {
                let mut next: Bytes = Bytes::with_capacity(cap as usize);
                rt::push_bytes(&mut next, &bytes);
                bytes = next;
            } else {
                bytes_reserve(&mut bytes, doubled - len);
            }
        }
        let spare: u64 = bytes.capacity() as u64 - len;
        let want: u64 = if rem < spare { rem } else { spare };
        let n: u64 = rt::sys::stdio::read_in_max(&mut bytes, want)?;
        if bytes.len() as u64 > cap {
            return Err(rt::sys::io(IoKind::Invalid, "<stdin>"));
        }
        if n == 0 {
            break;
        }
    }
    Ok(bytes)
}

// std/sys/host.blood
/// Writes `bytes` to standard output, returning `false` only for `std.sys.IoKind.BrokenPipe`
/// (how the system layer reports `EPIPE`); any other `IoError` propagates with its kind and path.
///
/// Unlike [[std.sys.Stdio.write_out_no_sigpipe]] and [[std.sys.Stdio.write_err_bytes_no_sigpipe]],
/// `write_out` on `SystemStdio` does not suppress `SIGPIPE`, and Blood does not alter its
/// inherited disposition at startup (defaulting to `SIG_DFL` unless inherited as `SIG_IGN`). On
/// POSIX, when `SIGPIPE` has its default disposition, call `std.sys.Process.ignore_sigpipe()`
/// (on the native `std.sys.SystemProcess` layer) or hold `std.sys.ignore_sigpipe_scoped()` before
/// writing to a pipe so a closed reader yields `EPIPE` (`false`) instead of terminating the
/// process, or call [[std.sys.Stdio.write_out_no_sigpipe]] directly and handle
/// `std.sys.IoKind.BrokenPipe`.
pub fn write_out_or_broken_pipe(bytes: &[u8]) -> Result<bool, IoError> {
    Ok(
        match 'try_1: {
            match rt::sys::stdio::write_out(bytes) {
                Ok(v) => v,
                Err(e) => break 'try_1 Err(e),
            };
            Ok(true)
        } {
            Ok(v) => v,
            Err(IoError { kind, path }) => {
                if matches!(kind, IoKind::BrokenPipe) {
                    false
                } else {
                    return Err(IoError { kind, path });
                }
            }
        },
    )
}

// std/test/layers.blood
/// Internal control service for `std.sys.Stdio.Capture` (no duplicate `std.sys.Stdio` ops).
/// Call `std.sys.Stdio.Capture.{feed, feed_text, set_tty, stdout_bytes, stderr_bytes, stdout_text,
/// stderr_text, stdin_left, clear_stdout, clear_stderr}` rather than its ops directly; list
/// `std.sys.Stdio.CaptureControl` in `needs { ... }` on helpers that drive captured stdio.
pub trait CaptureControl: Send + Sync {
    /// Appends `bytes` to the input a later `read_in` hands out.
    fn feed(&self, bytes: &[u8]) {
        rt::service::undefined("std.sys.Stdio.CaptureControl.feed")
    }
    /// Appends `s`'s bytes to the input a later `read_in` hands out.
    fn feed_text(&self, s: &str) {
        rt::service::undefined("std.sys.Stdio.CaptureControl.feed_text")
    }
    /// Makes `is_tty` answer `on` for every descriptor.
    fn set_tty(&self, on: bool) {
        rt::service::undefined("std.sys.Stdio.CaptureControl.set_tty")
    }
    /// stdout's bytes so far, as a fresh independent list without draining.
    fn stdout_bytes(&self) -> Vec<u8> {
        rt::service::undefined("std.sys.Stdio.CaptureControl.stdout_bytes")
    }
    /// stderr's bytes so far, as a fresh independent list without draining.
    fn stderr_bytes(&self) -> Vec<u8> {
        rt::service::undefined("std.sys.Stdio.CaptureControl.stderr_bytes")
    }
    /// stdout's bytes as UTF-8 text without draining, or `Malformed` at the first invalid byte.
    fn stdout_text(&self) -> Result<Str, Malformed> {
        rt::service::undefined("std.sys.Stdio.CaptureControl.stdout_text")
    }
    /// stderr's bytes as UTF-8 text without draining, or `Malformed` at the first invalid byte.
    fn stderr_text(&self) -> Result<Str, Malformed> {
        rt::service::undefined("std.sys.Stdio.CaptureControl.stderr_text")
    }
    /// How many input bytes have not been read yet.
    fn stdin_left(&self) -> u64 {
        rt::service::undefined("std.sys.Stdio.CaptureControl.stdin_left")
    }
    /// Forgets everything written to stdout, keeping the input and stderr.
    fn clear_stdout(&self) {
        rt::service::undefined("std.sys.Stdio.CaptureControl.clear_stdout")
    }
    /// Forgets everything written to stderr, keeping the input and stdout.
    fn clear_stderr(&self) {
        rt::service::undefined("std.sys.Stdio.CaptureControl.clear_stderr")
    }
}
pub static CAPTURE_CONTROL: rt::service::Service<dyn CaptureControl> = rt::service::Service::new();

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub struct Short;
#[cfg(test)]
impl Short {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for Short {
    /// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
    /// of input. A failure names `"<stdin>"`.
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        rt::sys::stdio::read_in(into)
    }
    /// Writes all of `bytes` to standard output. A failure names `"<stdout>"`.
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out(bytes)
    }
    fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
        let n = (bytes.len() as u64).min(2);
        rt::sys::stdio::write_out(&bytes[..n as usize])?;
        *written = n;
        Err(rt::sys::io_of(libc::EAGAIN, "<stdout>"))
    }
    /// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes(bytes)
    }
    /// Writes `s` and a newline to standard error in one write; a failed write is dropped.
    fn eprintln(&self, s: &str) {
        rt::sys::stdio::eprintln(s)
    }
    /// Whether descriptor `fd` (`0` stdin, `1` stdout, `2` stderr) refers to a terminal (`isatty(3)`).
    fn is_tty(&self, fd: i32) -> bool {
        rt::sys::stdio::is_tty(fd)
    }
    /// Reads once from standard input onto the end of `into`, appending at most `max_bytes` bytes
    /// even when `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately
    /// without reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap
    /// from end of input). On [[std.sys.SystemStdio]] for POSIX/WASM, the single read requests
    /// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
    /// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
    /// stream), reuses existing spare capacity without allocating when it already covers the
    /// request, retries `EINTR`, and leaves `into`'s length and existing bytes unchanged on EOF or
    /// error (capacity may have grown). On Windows, redirected handles request at most
    /// `min(max_bytes, std.sys.READ_SPARE)` bytes (delivering partial bytes on `ERROR_MORE_DATA`
    /// and avoiding zero-filling large spare tails); interactive consoles decode UTF-16 via
    /// `ReadConsoleW` under a dedicated console lock, fetching at most `(max_bytes - 1) / 3` code
    /// units (plus 1 trailing low surrogate when needed) for `max_bytes >= 4` and reading at the
    /// granularity of one Unicode scalar for `1 <= max_bytes <= 3` while buffering the remaining
    /// `0..=3` UTF-8 bytes in a per-process spill slot keyed by the console handle so subsequent
    /// `read_in` or `read_in_max` calls never lose bytes or exceed `max_bytes`. A failure names
    /// `"<stdin>"`. Layers that do not override this op fail `std.os.ENOTSUP` naming `"<stdin>"`
    /// (even when `max_bytes == 0`) rather than calling [[std.sys.Stdio.read_in]] and truncating,
    /// which would discard unread bytes from a non-seekable stream.
    fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
        rt::sys::stdio::read_in_max(_into, _max_bytes)
    }
    /// Writes all of `bytes` to standard output without letting a closed stdout pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS,
    /// and any failure names `"<stdout>"`. Linux blocks `SIGPIPE` on only the calling thread via
    /// `pthread_sigmask` around the write to descriptor `1`, drains a resulting broken-pipe signal
    /// via zero-timeout `sigtimedwait` (preserving a `SIGPIPE` that was already blocked and
    /// pending on entry), and unblocks `SIGPIPE` only if it started unblocked and draining
    /// succeeded; macOS acquires a process-wide refcounted `F_SETNOSIGPIPE` guard on stdout's
    /// open file description (fd `1`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `1` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `2` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers inheriting the default body (neither overriding this op nor forwarding it with `..`)
    /// delegate directly to [[std.sys.Stdio.write_out]]: the default body performs no descriptor
    /// `1` or signal-mask operations of its own and propagates any `IoError` from `write_out`
    /// unchanged. Forwarding wrappers using `..` without overriding this op forward it to the
    /// captured `Stdio` provider, bypassing any `write_out` override on the wrapper.
    fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_out_no_sigpipe(bytes)
    }
    /// Writes all of `bytes` to standard error without letting a closed stderr pipe kill the
    /// process via `SIGPIPE` when `SIGPIPE` is at `SIG_DFL` (Blood's startup default).
    ///
    /// On [[std.sys.SystemStdio]], empty `bytes` returns immediately without calling into the OS;
    /// Linux blocks `SIGPIPE` on only the calling thread via `pthread_sigmask` around the write
    /// to descriptor `2`, drains a resulting broken-pipe signal via zero-timeout `sigtimedwait`
    /// (preserving a `SIGPIPE` that was already blocked and pending on entry), and unblocks
    /// `SIGPIPE` only if it started unblocked and draining succeeded; macOS acquires a
    /// process-wide refcounted `F_SETNOSIGPIPE` guard on stderr's
    /// open file description (fd `2`) under `SIG_TBL_LOCK` (`RtRoot[ROOT_SIGNALS_TABLE]`),
    /// releasing the lock before writing and restoring `0` when the last concurrent caller exits
    /// if the `0 -> 1` caller observed it clear, propagating any `fcntl` error before writing;
    /// Windows and WebAssembly have no `SIGPIPE` and write directly. Because macOS tracks fd `1`
    /// and fd `2` in separate refcount slots, this assumes fd `2` is not concurrently swapped via
    /// `dup2` and does not share an open file description with fd `1` (such as `2>&1`), where the
    /// first owning slot to exit can restore `0` while a concurrent write on the other descriptor
    /// is still in flight.
    ///
    /// Layers that do not override this op delegate to [[std.sys.Stdio.write_err_bytes]] without
    /// touching descriptor `2` or the thread's signal mask. A failure names `"<stderr>"`.
    fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
        rt::sys::stdio::write_err_bytes_no_sigpipe(bytes)
    }
}

// std/sys/host.blood
/// Inspect descriptor 0 through the active Fs layer, leaving stdin open.
#[cfg(test)]
pub fn stdin_stat() -> Option<Stat> {
    rt::sys::stdin_stat()
}

// std/io.blood
#[cfg(test)]
pub(crate) fn flush_out(buf: &mut Bytes) -> Result<(), IoError> {
    if buf.is_empty() {
        return Ok(());
    }
    let mut written: u64 = 0;
    let end_1__ = { rt::sys::stdio::write_out_progress(buf, &mut written) };
    buf.drain(..written as usize);
    end_1__
}

// std/sys_host_tests.blood
#[cfg(test)]
/// Custom `Stdio` layer omitting `write_out_no_sigpipe` so a forked POSIX child can verify the
/// default body leaves `SIGPIPE` unmasked during `write_out` and propagates its own `IoError`.
#[cfg(test)]
pub struct UnmaskedOut;
#[cfg(test)]
impl UnmaskedOut {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        STDIO.provide(layer)
    }
}
#[cfg(test)]
impl Stdio for UnmaskedOut {
    fn read_in(&self, _into: &mut Bytes) -> Result<u64, IoError> {
        Ok(0)
    }
    fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
        if !matches!(rt::posix_sigpipe_blocked(), Some(false)) {
            return Err(rt::sys::io_of(libc::EINVAL, "/masked"));
        }
        Err(rt::sys::io_of(libc::EPIPE, "/custom/stdout"))
    }
    fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
        Ok(())
    }
    fn eprintln(&self, _s: &str) {}
    fn is_tty(&self, _fd: i32) -> bool {
        false
    }
}
