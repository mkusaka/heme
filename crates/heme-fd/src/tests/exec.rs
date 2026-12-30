//! `apps/bfd/exec_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_output::*;
#[allow(unused_imports)]
use crate::tests_owner::*;
#[allow(unused_imports)]
use crate::tests_pattern::*;
#[allow(unused_imports)]
use crate::tests_tracked::*;
#[allow(unused_imports)]
use crate::tests_walk::*;

pub struct ExecFailStdout {
kind: IoKind,
}
impl ExecFailStdout {
pub fn provide(kind: IoKind) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { kind });
rt::sys::STDIO.provide(layer)
}
}
impl rt::sys::Stdio for ExecFailStdout {
/// Reads once from standard input onto the end of `into`: how many bytes landed, `0` at end
/// of input. A failure names `"<stdin>"`.
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
fn write_out(&self, _bytes: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(self.kind, "<stdout>"))
}
/// Receives a zero cursor and records the accepted prefix even on failure. The default
/// can only record a successful whole write.
fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
rt::sys::stdio::write_out_progress(bytes, written)
}
/// Writes all of `bytes` to standard error. A failure names `"<stderr>"`.
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
/// Writes `s` and a newline to standard error in one write; a failed write is dropped.
///
/// On [[std.sys.SystemStdio]], this suppresses `SIGPIPE` through the same guarded stderr path
/// as [[std.sys.Stdio.write_err_bytes_no_sigpipe]], dropping any guard `fcntl` or write error,
/// and carries the same Linux signal-mask and macOS `dup2` / shared open file description
/// (`2>&1`) assumptions documented there. Custom `Stdio` layers define their own behavior.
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
/// open file description (fd `1`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
/// (`RtRoot[ROOT_SIGNALS_TABLE]`),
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
/// open file description (fd `2`) under `SIG_TBL_STDIO_NOSIGPIPE_LOCK`
/// (`RtRoot[ROOT_SIGNALS_TABLE]`),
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

pub struct ExecFailStderr {
kind: IoKind,
}
impl ExecFailStderr {
pub fn provide(kind: IoKind) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { kind });
rt::sys::STDIO.provide(layer)
}
}
impl rt::sys::Stdio for ExecFailStderr {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
/// Writes all of `bytes` to standard output. A failure names `"<stdout>"`.
fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out(bytes)
}
fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
rt::sys::stdio::write_out_progress(bytes, written)
}
fn write_err_bytes(&self, _bytes: &[u8]) -> Result<(), IoError> {
Err(rt::sys::io(self.kind, "<stderr>"))
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s)
}
fn is_tty(&self, fd: i32) -> bool {
rt::sys::stdio::is_tty(fd)
}
fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::stdio::read_in_max(_into, _max_bytes)
}
fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out_no_sigpipe(bytes)
}
fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes_no_sigpipe(bytes)
}
}

pub(crate) fn unwrap_exec(opt: &Option<Exec>) -> Exec {
match opt {
Some(e) => e.clone(),
None => {
assert!(false);
Exec { batch: false, words: Vec::new() }
},
}
}

#[test]
fn forward_out_distinguishes_ok_epipe_and_non_epipe_stdout_write_errors() {
rt::testing::check(|| {
{
let _layer_4 = rt::sys::stdio::Capture::provide();

let sample: BytesOutput = BytesOutput { status: Exit::Code(0), stdout: "hello\n".as_bytes().to_vec(), stderr: Vec::new(), truncated: false, timed_out: false, elapsed_ms: 0, spawn: None };
assert!(matches!(forward_out(&sample), ForwardOut::Ok));
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "hello\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text().unwrap_or_default(), "");
rt::sys::stdio::Capture::clear_stderr();
let ep: ForwardOut = {
let _layer_1 = ExecFailStdout::provide(IoKind::BrokenPipe);

forward_out(&sample)
};
assert!(matches!(ep, ForwardOut::Epipe));
assert_eq!(&*rt::sys::stdio::Capture::stderr_text().unwrap_or_default(), "");
let enospc: IoKind = IoKind::Other(libc::ENOSPC);
rt::sys::stdio::Capture::clear_stderr();
let err: ForwardOut = {
let _layer_2 = ExecFailStdout::provide(enospc);

forward_out(&sample)
};
assert!(matches!(err, ForwardOut::Err));
assert!(rt::sys::stdio::Capture::stderr_text().unwrap_or_default().contains("hfd: could not forward a command's output"));
let empty: BytesOutput = BytesOutput { status: Exit::Code(0), stdout: Vec::new(), stderr: Vec::new(), truncated: false, timed_out: false, elapsed_ms: 0, spawn: None };
assert!(matches!({
let _layer_3 = ExecFailStdout::provide(enospc);

forward_out(&empty)
}, ForwardOut::Ok));
Ok(())
}
});
}

#[test]
fn forward_out_writes_raw_child_stderr_bytes_through_stdio_and_ignores_stderr_write_errors() {
rt::testing::check(|| {
{
let _layer_7 = rt::sys::stdio::Capture::provide();

let sample = BytesOutput { status: Exit::Code(0), stdout: "out\n".as_bytes().to_vec(), stderr: vec![0x65, 0x72, 0x72, 0xff, 0x00, 0x0a], truncated: false, timed_out: false, elapsed_ms: 0, spawn: None };
cli_test_clear();
let ok = forward_out(&sample);
assert!(matches!(ok, ForwardOut::Ok));
assert!(&rt::sys::stdio::Capture::stdout_bytes() == b"out\n");
let got_err = rt::sys::stdio::Capture::stderr_bytes();
assert!(&got_err == &sample.stderr);
cli_test_clear();
let ep = {
let _layer_5 = ExecFailStdout::provide(IoKind::BrokenPipe);

forward_out(&sample)
};
assert!(matches!(ep, ForwardOut::Epipe));
assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 0);
cli_test_clear();
let ignored = {
let _layer_6 = ExecFailStderr::provide(IoKind::Other(libc::ENOSPC));

forward_out(&sample)
};
assert!(matches!(ignored, ForwardOut::Ok));
assert!(&rt::sys::stdio::Capture::stdout_bytes() == b"out\n");
assert_eq!(rt::sys::stdio::Capture::stderr_bytes().len() as u64, 0);
Ok(())
}
});
}

#[test]
fn exec_run_and_exec_run_many_exit_0_on_epipe_and_1_on_non_epipe_stdout_write_failure() {
rt::testing::check(|| {
{
let _layer_13 = rt::sys::SystemProcess::provide();
let _layer_14 = rt::sys::stdio::Capture::provide();

let one: Exec = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("ok:{}")], false));
let batch: Exec = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("batch:{}")], true));
let second: Exec = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("next:{}")], false));
let stacked: [Exec; 2] = [one.clone(), second];
let blob: Vec<u8> = "alpha\0beta".as_bytes().to_vec();
let enospc: IoKind = IoKind::Other(libc::ENOSPC);
rt::sys::stdio::Capture::clear_stderr();
let rc_one_ep: u8 = {
let _layer_8 = ExecFailStdout::provide(IoKind::BrokenPipe);

Exec::run(&one, &blob, 1, &None, 0, &None)
};
assert!(rc_one_ep == 0 && rt::sys::stdio::Capture::stderr_text().unwrap_or_default() == "");
let rc_one_err: u8 = {
let _layer_9 = ExecFailStdout::provide(enospc);

Exec::run(&one, &blob, 1, &None, 0, &None)
};
assert!(rc_one_err == 1 && rt::sys::stdio::Capture::stderr_text().unwrap_or_default().contains("hfd: could not forward a command's output"));
rt::sys::stdio::Capture::clear_stderr();
let rc_batch_err: u8 = {
let _layer_10 = ExecFailStdout::provide(enospc);

Exec::run(&batch, &blob, 1, &None, 0, &None)
};
assert!(rc_batch_err == 1 && rt::sys::stdio::Capture::stderr_text().unwrap_or_default().contains("hfd: could not forward a command's output"));
rt::sys::stdio::Capture::clear_stderr();
let rc_many_ep: u8 = {
let _layer_11 = ExecFailStdout::provide(IoKind::BrokenPipe);

Exec::run_many(&stacked, &blob, 1, &None, 0, &None)
};
assert!(rc_many_ep == 0 && rt::sys::stdio::Capture::stderr_text().unwrap_or_default() == "");
let rc_many_err: u8 = {
let _layer_12 = ExecFailStdout::provide(enospc);

Exec::run_many(&stacked, &blob, 1, &None, 0, &None)
};
assert!(rc_many_err == 1 && rt::sys::stdio::Capture::stderr_text().unwrap_or_default().contains("hfd: could not forward a command's output"));
Ok(())
}
});
}

#[test]
fn fast_batch_helpers_extfilter_widths_and_simd_cstr_end() {
rt::testing::check(|| {
for (e, good, bad) in [(Str::new(), Str::lit("a."), Str::lit(".")), (Str::lit("c"), Str::lit("a.C"), Str::lit(".c")), (Str::lit("RS"), Str::lit("a.Rs"), Str::lit("ars")), (Str::lit("txt"), Str::lit("f.TXT"), Str::lit(".txt")), (Str::lit("Toml"), Str::lit("a.TOML"), Str::lit("a.tom")), (Str::lit("blood"), Str::lit("main.BLOOD"), Str::lit("main.bloo")), (Str::lit("custom"), Str::lit("x.Custom"), Str::lit("x.custo")), (Str::lit("RS"), Str::lit("a.RS"), Str::lit("a.xs")), (Str::lit("txt"), Str::lit("f.txt"), Str::lit("f.axt")), (Str::lit("txt"), Str::lit("f.txt"), Str::lit("f_txt")), (Str::lit("Toml"), Str::lit("a.toml"), Str::lit("a.xoml")), (Str::lit("blood"), Str::lit("main.blood"), Str::lit("main.bxood")), (Str::lit("custom"), Str::lit("x.custom"), Str::lit("x.cuxtom")), (Str::lit("mp4"), Str::lit("a.MP4"), Str::lit("a.mq4")), (Str::lit("7z"), Str::lit("a.7Z"), Str::lit("a.8z"))].iter() {
let ef: ExtFilter = ExtFilter::new(&vec![rt::owned(&e)], &Vec::new());
assert!(ExtFilter::matches(&ef, good.as_bytes()) && !ExtFilter::matches(&ef, bad.as_bytes()));
}
for &nlen in [1u64, 5u64, 15u64, 16u64, 17u64, 31u64, 32u64, 33u64, 40u64, 48u64, 70u64].iter() {
let mut b: Bytes = Bytes::with_capacity((nlen + 4) as usize);
for _ in 0u64..nlen {
rt::push_byte(&mut b, b'a');
}
rt::push_byte(&mut b, 0);
rt::push_byte(&mut b, b'z');
rt::push_byte(&mut b, 0);
assert_eq!(linux_cstr_end(&b, 0, b.len() as u64), nlen);
}
// n >= 64 with non-zero start (ignoring earlier NUL) and end < len clamping (32B & 16B paths).
for &nlen in [40u64, 48u64, 70u64].iter() {
let mut b: Bytes = Bytes::with_capacity(96);
for k in 0u64..96 {
rt::push_byte(&mut b, if k == 2 || k == 7 + nlen {
0
} else {
b'a'
});
}
assert_eq!(linux_cstr_end(&b, 7, 96), 7 + nlen);
assert_eq!(linux_cstr_end(&b, 7, 7 + nlen - 5), 7 + nlen - 5);
}
let mut b52: Bytes = Bytes::with_capacity(52);
for k in 0u64..52 {
rt::push_byte(&mut b52, if k == 40 {
0
} else {
b'a'
});
}
assert_eq!(linux_cstr_end(&b52, 0, 52), 40);
assert_eq!(linux_cstr_end(&b52, 0, 36), 36);
let mut nonul: Bytes = Bytes::with_capacity(72);
for _ in 0u64..72 {
rt::push_byte(&mut nonul, b'x');
}
assert_eq!(linux_cstr_end(&nonul, 0, 72), 72);
assert_eq!(linux_cstr_end(&nonul, 5, 50), 50);
assert_eq!(linux_cstr_end(&nonul, 0, 48), 48);
assert_eq!(linux_cstr_end(b"abcdef", 0, 6), 6);
Ok(())
});
}

#[test]
fn exec_setup_clamps_huge_j_without_overflow_and_exec_streams_multiple_windows_in_order() {
rt::testing::check(|| {
assert_eq!(heme_walk::compute_fd_plan_for_reserved(u64::MAX, 16, 16, EXEC_FD_RESERVE).workers, 3);
assert_eq!(heme_walk::compute_fd_plan_for_reserved(u64::MAX, 16, 17, EXEC_FD_RESERVE).workers, 4);
{
let _layer_23 = rt::sys::SystemProcess::provide();
let _layer_24 = rt::sys::stdio::Capture::provide();

assert!(matches!(exec_setup(b"", u64::MAX, &None), None));
let want_max = heme_walk::compute_fd_plan_reserved(u64::MAX, EXEC_FD_RESERVE).workers;
for &req in [0u64, 1u64, heme_walk::MAX_WORKERS + 100, u64::MAX / 4, u64::MAX].iter() {
let Some((_, _, width, window)) = exec_setup(b"a\0b", req, &None) else {
assert!(false);
return Ok(());
};
assert!(width >= 1 && width <= heme_walk::MAX_WORKERS);
assert_eq!(window, width * EXEC_WINDOW_WAVES);
if req == 1 {
assert!(width == 1 && window == EXEC_WINDOW_WAVES);
}
if req > heme_walk::MAX_WORKERS {
assert_eq!(width, want_max);
}
}
let one = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], false));
let batch = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], true));
let stacked: [Exec; 2] = [unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("a:{}")], false)), unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("b:{}")], false))];
// Huge -j runs cleanly across -x, -X, and stacked -x without overflowing width * 8 or start + window.
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run(&one, b"alpha\0beta", u64::MAX, &None, 0, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "alpha\nbeta\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run(&batch, b"alpha\0beta", u64::MAX, &None, 0, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "alpha beta\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run_many(&stacked, b"alpha\0beta", u64::MAX, &None, 0, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "a:alpha\nb:alpha\na:beta\nb:beta\n");
// 10 paths with threads = 1 (window = 8) cross a window boundary (8 + 2) in exact order.
let ten = *b"p0\0p1\0p2\0p3\0p4\0p5\0p6\0p7\0p8\0p9";
let want_lines = "p0\np1\np2\np3\np4\np5\np6\np7\np8\np9\n";
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run(&one, &ten, 1, &None, 0, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), AsRef::<str>::as_ref(&want_lines));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run(&batch, &ten, 1, &None, 1, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), AsRef::<str>::as_ref(&want_lines));
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run(&batch, &ten, 1, &None, 2, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "p0 p1\np2 p3\np4 p5\np6 p7\np8 p9\n");
rt::sys::stdio::Capture::clear_stdout();
assert_eq!(Exec::run_many(&stacked, &ten, 1, &None, 0, &None), 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "a:p0\nb:p0\na:p1\nb:p1\na:p2\nb:p2\na:p3\nb:p3\na:p4\nb:p4\na:p5\nb:p5\na:p6\nb:p6\na:p7\nb:p7\na:p8\nb:p8\na:p9\nb:p9\n");
Ok(())
}
});
}

#[derive(Debug)]
pub(crate) struct ExecSavedSigpipe {
linux: LinuxSigaction,
darwin: DarwinSigaction,
}

impl ExecSavedSigpipe {
pub(crate) fn handler(&self) -> u64 {
if cfg!(target_os = "linux") {
self.linux.handler
} else if cfg!(target_os = "macos") {
self.darwin.handler
} else {
rt::os::SIG_DFL
}
}
}

pub(crate) fn exec_sigpipe(handler: Option<u64>) -> Result<ExecSavedSigpipe, Errno> {
assert!(matches!(handler, None | Some(rt::os::SIG_DFL | rt::os::SIG_IGN)));
let mut orig_linux = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
let mut orig_darwin = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
if cfg!(target_os = "linux") {
let act: Option<LinuxSigaction> = match handler {
Some(h) => Some(LinuxSigaction { handler: h, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 }),
None => None,
};
// SAFETY: Only query the disposition or install SIG_DFL or SIG_IGN, checked above.
let _ = unsafe { rt::host::sys::proc_sys::linux_sigaction(rt::sys::SIGPIPE, act, &mut orig_linux) }?;
} else if cfg!(target_os = "macos") {
let act: Option<DarwinSigaction> = match handler {
Some(h) => Some(DarwinSigaction { handler: h, mask: 0, flags: 0 }),
None => None,
};
// SAFETY: Only query the disposition or install SIG_DFL or SIG_IGN, checked above.
let _ = unsafe { rt::host::sys::proc_sys::darwin_sigaction(rt::sys::SIGPIPE, act, &mut orig_darwin) }?;
}
Ok(ExecSavedSigpipe { linux: orig_linux, darwin: orig_darwin })
}

pub(crate) fn exec_restore_sigpipe(saved: &ExecSavedSigpipe) {
if cfg!(target_os = "linux") {
let mut dummy = LinuxSigaction { handler: 0, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
// SAFETY: Restore the SIGPIPE action returned by linux_sigaction in exec_sigpipe.
let _ = unsafe { rt::host::sys::proc_sys::linux_sigaction(rt::sys::SIGPIPE, Some(saved.linux), &mut dummy) };
} else if cfg!(target_os = "macos") {
let mut dummy = DarwinSigaction { handler: 0, mask: 0, flags: 0 };
// SAFETY: Restore the SIGPIPE action returned by darwin_sigaction in exec_sigpipe.
let _ = unsafe { rt::host::sys::proc_sys::darwin_sigaction(rt::sys::SIGPIPE, Some(saved.darwin), &mut dummy) };
}
}

pub struct ExecRequireSigpipeIgnored;
impl ExecRequireSigpipeIgnored {
pub fn provide() -> rt::service::Provided {
rt::sys::STDIO.provide_fixed(&(&Self as &dyn rt::sys::Stdio))
}
}
impl rt::sys::Stdio for ExecRequireSigpipeIgnored {
fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::stdio::read_in(into)
}
fn write_out(&self, data: &[u8]) -> Result<(), IoError> {
let cur = match 'try_25: {
Ok((match exec_sigpipe(None) { Ok(v) => v, Err(e) => break 'try_25 Err(e) }).handler())
} { Ok(v) => v, Err(Errno { code }) => return Err(rt::sys::io_of(code, "<sigpipe>")), };
if cur != rt::os::SIG_IGN {
return Err(rt::sys::io(IoKind::Other(libc::EINVAL), "<sigpipe>"));
}
rt::sys::stdio::write_out(data)
}
fn write_out_progress(&self, bytes: &[u8], written: &mut u64) -> Result<(), IoError> {
rt::sys::stdio::write_out_progress(bytes, written)
}
fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes(bytes)
}
fn eprintln(&self, s: &str) {
rt::sys::stdio::eprintln(s)
}
fn is_tty(&self, fd: i32) -> bool {
rt::sys::stdio::is_tty(fd)
}
fn read_in_max(&self, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::stdio::read_in_max(_into, _max_bytes)
}
fn write_out_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_out_no_sigpipe(bytes)
}
fn write_err_bytes_no_sigpipe(&self, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::stdio::write_err_bytes_no_sigpipe(bytes)
}
}

pub(crate) fn exec_words_scoped(words: &[Str]) -> u8 {
let mut raw: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
raw.push(bytes_from_slice(w.as_bytes()));
}
exec_raw_words_scoped(&raw)
}

#[test]
fn exec_raw_words_scoped_keeps_sigpipe_default_in_x_x_children_and_preserves_inherited_sig_ign() {
rt::testing::check(|| {
if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
return Ok(());
}
{
let _layer_33 = rt::sys::SystemFs::provide();
let _layer_34 = rt::sys::SystemProcess::provide();
let _layer_35 = rt::sys::env::Test::provide();
let _layer_36 = rt::sys::stdio::Capture::provide();
let _layer_37 = rt::sys::clock::Live::provide();

let saved = exec_sigpipe(Some(rt::os::SIG_DFL))?;
let end_27__ = 'defer_27: {
let root = {
let _layer_28 = rt::sys::SystemEnv::provide();

match fresh("bfd_sigpipe") { Ok(v) => v, Err(e) => break 'defer_27 Err(e.into()) }
};
let end_29__ = 'defer_29: {
match rt::sys::fs::write(&rt::path::join(&root, "a.txt"), &bytes("x")) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
// Parent ignores SIGPIPE while running and restores SIG_DFL on return.
rt::sys::stdio::Capture::clear_stdout();
let v_rc = {
let _layer_30 = ExecRequireSigpipeIgnored::provide();

exec_words_scoped(&[Str::lit("-V")])
};
assert_eq!(v_rc, 0);
assert!(rt::sys::stdio::Capture::stdout_text().unwrap_or_default().contains(VERSION));
assert_eq!((match exec_sigpipe(None) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) }).handler(), rt::os::SIG_DFL);
let probe = "echo ran; kill -PIPE $$; echo survived";
// -x, -X, and stacked -x (Exec.run_many) all reset the owned SIG_IGN to SIG_DFL.
for &flag in ["-x", "-X"].iter() {
cli_test_clear();
let rc = exec_words_scoped(&[rt::owned(&flag), Str::lit("/bin/sh"), Str::lit("-c"), rt::owned(&probe), Str::lit("_"), Str::lit(";"), Str::new(), root.clone()]);
assert_eq!(rc, 1);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "ran\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text().unwrap_or_default(), "");
assert_eq!((match exec_sigpipe(None) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) }).handler(), rt::os::SIG_DFL);
}
cli_test_clear();
let many_rc = exec_words_scoped(&[Str::lit("-x"), Str::lit("/bin/sh"), Str::lit("-c"), Str::lit("echo first"), Str::lit("_"), Str::lit(";"), Str::lit("-x"), Str::lit("/bin/sh"), Str::lit("-c"), rt::owned(&probe), Str::lit("_"), Str::lit(";"), Str::new(), root.clone()]);
assert_eq!(many_rc, 1);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "first\nran\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text().unwrap_or_default(), "");
assert_eq!((match exec_sigpipe(None) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) }).handler(), rt::os::SIG_DFL);
// An inherited SIG_IGN (such as `trap '' PIPE`) stays ignored in children and after return.
let _ = match exec_sigpipe(Some(rt::os::SIG_IGN)) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) };
for &flag in ["-x", "-X"].iter() {
cli_test_clear();
let rc = exec_words_scoped(&[rt::owned(&flag), Str::lit("/bin/sh"), Str::lit("-c"), rt::owned(&probe), Str::lit("_"), Str::lit(";"), Str::new(), root.clone()]);
assert_eq!(rc, 0);
assert_eq!(&*rt::sys::stdio::Capture::stdout_text().unwrap_or_default(), "ran\nsurvived\n");
assert_eq!(&*rt::sys::stdio::Capture::stderr_text().unwrap_or_default(), "");
assert_eq!((match exec_sigpipe(None) { Ok(v) => v, Err(e) => break 'defer_29 Err(e.into()) }).handler(), rt::os::SIG_IGN);
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_29__
};
exec_restore_sigpipe(&saved);
end_27__
}
});
}

#[test]
fn render_applies_path_separator_after_placeholder_extraction() {
rt::testing::check(|| {
let Word::Tokens(ts) = parse_word("{}|{/}|{//}|{.}|{/.}|pre/{//}|{{}}") else {
assert!(false);
return Ok(());
};
let cases: [(Str, Option<Str>, Str); 15] = [(Str::lit("a/b/file.txt"), Some(Str::lit(":")), Str::lit("a:b:file.txt|file.txt|a:b|a:b:file|file|pre/a:b|{}")), (Str::lit("a/b/file.txt"), Some(Str::lit("::")), Str::lit("a::b::file.txt|file.txt|a::b|a::b::file|file|pre/a::b|{}")), (Str::lit("a/b/file.txt"), Some(Str::lit("\\")), Str::lit("a\\b\\file.txt|file.txt|a\\b|a\\b\\file|file|pre/a\\b|{}")), (Str::lit("a/b/file.txt"), Some(Str::lit(".")), Str::lit("a.b.file.txt|file.txt|a.b|a.b.file|file|pre/a.b|{}")), (Str::lit("a/b/file.txt"), Some(Str::new()), Str::lit("abfile.txt|file.txt|ab|abfile|file|pre/ab|{}")), (Str::lit("a/b/file.txt"), Some(Str::lit("/")), Str::lit("a/b/file.txt|file.txt|a/b|a/b/file|file|pre/a/b|{}")), (Str::lit("a/b/file.txt"), None, Str::lit("a/b/file.txt|file.txt|a/b|a/b/file|file|pre/a/b|{}")), (Str::lit("a.d/file"), Some(Str::lit(":")), Str::lit("a.d:file|file|a.d|a.d:file|file|pre/a.d|{}")), (Str::lit("a.d/file"), Some(Str::lit(".")), Str::lit("a.d.file|file|a.d|a.d.file|file|pre/a.d|{}")), (Str::lit("a/b/.hidden"), Some(Str::lit(":")), Str::lit("a:b:.hidden|.hidden|a:b|a:b:.hidden|.hidden|pre/a:b|{}")), (Str::lit("a/b/file.tar.gz"), Some(Str::lit(":")), Str::lit("a:b:file.tar.gz|file.tar.gz|a:b|a:b:file.tar|file.tar|pre/a:b|{}")), (Str::lit("file.txt"), Some(Str::lit(":")), Str::lit("file.txt|file.txt|.|file|file|pre/.|{}")), (Str::lit("./a/b/file.txt"), Some(Str::lit(":")), Str::lit(".:a:b:file.txt|file.txt|.:a:b|a:b:file|file|pre/.:a:b|{}")), (Str::lit("./-dash.txt"), Some(Str::lit(":")), Str::lit(".:-dash.txt|-dash.txt|.|-dash|-dash|pre/.|{}")), (Str::lit("/file.txt"), Some(Str::lit(":")), Str::lit(":file.txt|file.txt|:|:file|file|pre/:|{}"))];
for (path, sep, want) in cases.iter() {
let got: Bytes = render(&ts, path.as_bytes(), sep);
assert_eq!(&*rt::text::from_utf8_lossy(&got), AsRef::<str>::as_ref(&want));
}
Ok(())
});
}

#[test]
fn batch_end_with_counts_mapped_path_separator_bytes_for_implicit_and_explicit() {
rt::testing::check(|| {
let paths: [Bytes; 2] = [bytes_of(b"a/b/c"), bytes_of(b"d/e/f")];
let imp: Exec = unwrap_exec(&Exec::parse(&vec![Str::lit("echo")], true));
let exp: Exec = unwrap_exec(&Exec::parse(&vec![Str::lit("echo"), Str::lit("{}")], true));
assert_eq!(batch_end_with(&imp.words, &paths, 0, 20, 8, &None), 2);
assert_eq!(batch_end_with(&imp.words, &paths, 0, 20, 8, &Some(Str::lit("::::"))), 1);
assert_eq!(batch_end_with(&imp.words, &paths, 0, 29, 8, &Some(Str::lit("::::"))), 2);
assert_eq!(batch_end_with(&imp.words, &paths, 0, 13, 8, &None), 1);
assert_eq!(batch_end_with(&imp.words, &paths, 0, 13, 8, &Some(Str::new())), 2);
assert_eq!(batch_end_with(&exp.words, &paths, 0, 20, 8, &None), 2);
assert_eq!(batch_end_with(&exp.words, &paths, 0, 20, 8, &Some(Str::lit("::::"))), 1);
assert_eq!(batch_end_with(&exp.words, &paths, 0, 30, 8, &Some(Str::lit("::::"))), 2);
Ok(())
});
}

#[test]
fn path_separator_applies_after_capture_for_x_x_stacked_x_j_and_tracked() {
rt::testing::check(|| {
{
let _layer_42 = rt::sys::SystemFs::provide();
let _layer_43 = rt::sys::SystemProcess::provide();
let _layer_44 = rt::sys::env::Test::provide();
let _layer_45 = rt::sys::stdio::Capture::provide();
let _layer_46 = rt::sys::clock::Live::provide();

let root: Str = {
let _layer_39 = rt::sys::SystemEnv::provide();

fresh("bfd_exec_sep")?
};
let end_40__ = 'defer_40: {
match trk_write(&root, "a/b/file.txt", "x") { Ok(v) => v, Err(e) => break 'defer_40 Err(e.into()) };
let _ = match trk_ok(&root, &vec![Str::lit("init"), Str::lit("-q")]) { Ok(v) => v, Err(e) => break 'defer_40 Err(e.into()) };
let _ = match trk_ok(&root, &vec![Str::lit("add"), Str::lit("a/b/file.txt")]) { Ok(v) => v, Err(e) => break 'defer_40 Err(e.into()) };
let runs: [(Vec<Str>, Str); 7] = [(vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("1"), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::lit(":"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}|{/}|{//}|{.}|{/.}")], Str::lit(".:a:b:file.txt|file.txt|.:a:b|a:b:file|file\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("4"), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::lit(":"), Str::lit("-x"), Str::lit("echo"), Str::lit("{}|{/}|{//}|{.}|{/.}")], Str::lit(".:a:b:file.txt|file.txt|.:a:b|a:b:file|file\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::lit("::"), Str::lit("-x"), Str::lit("echo")], Str::lit(".::a::b::file.txt\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("-j"), Str::lit("2"), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::lit(":"), Str::lit("-x"), Str::lit("echo"), Str::lit("1:{/}"), Str::lit(";"), Str::lit("-x"), Str::lit("echo"), Str::lit("2:{//}")], Str::lit("1:file.txt\n2:.:a:b\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::lit(":"), Str::lit("-X"), Str::lit("echo"), Str::lit("{//}|{/.}")], Str::lit(".:a:b|file\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("-t"), Str::lit("f"), Str::lit("--path-separator"), Str::new(), Str::lit("-X"), Str::lit("echo")], Str::lit(".abfile.txt\n")), (vec![Str::lit("-C"), root.clone(), Str::lit("--tracked"), Str::lit("--path-separator"), Str::lit(":"), Str::lit("-x"), Str::lit("echo"), Str::lit("{/}|{//}|{.}|{/.}")], Str::lit("file.txt|.:a:b|a:b:file|file\n"))];
for (args, want) in runs.iter() {
let (rc, out, _err) = cli_test_capture(args);
assert_eq!(rc, 0);
assert_eq!(&*rt::text::from_utf8_lossy(&out), AsRef::<str>::as_ref(&want));
}
Ok(())
};
let _ = rt::sys::fs::remove_tree(&root);
end_40__
}
});
}
