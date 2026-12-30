//! `apps/bbat/main.blood`.
use crate::*;

/// Regular files at least this large are mapped read-only instead of copied into `in_buf`.
pub const MMAP_MIN_LEN: u64 = 65_536;

/// One write per slice when a pass-through runs off a mapping, so no chunk of the file is ever
/// copied into user space.
pub const MMAP_CHUNK: u64 = 1_048_576;

/// What one input did: finished, hit a closed reader, or could not be opened or read.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FileOutcome {
Done,
Printed,
BrokenPipe,
SinkFailed,
Failed,
PagerExited,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum InputWait {
Direct,
PollPager,
}

/// POSIX `S_IFMT` and `S_IFCHR` mode bits, used to probe only character devices with `isatty`.
pub(crate) const POSIX_S_IFMT: u16 = 0xF000;

pub(crate) const POSIX_S_IFCHR: u16 = 0x2000;

/// POSIX `F_GETFD` (`1` on both Linux and Darwin).
pub(crate) const POSIX_F_GETFD: i32 = 1;

pub(crate) fn posix_o_noctty() -> i32 {
if cfg!(target_os = "linux") {
0x100
} else {
0x20000
}
}

pub(crate) fn fd_is_closed(fd: i32) -> bool {
loop {
match rt::host::os::libc::fcntl(fd, POSIX_F_GETFD, 0) {
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) => return code == libc::EBADF,
Ok(_) => return false,
}
}
}

/// Defers spawning the pager (and guarding `SIGINT`) until `bbat` actually has output to write, so
/// waiting on bare/idle stdin or an unopened FIFO keeps default Ctrl-C termination. Holds at most
/// one lazily started `PagerWatchGuard` reused across all subsequent guarded `open`/`read` calls.
#[derive(Debug)]
pub(crate) struct LazySink {
pub want_pager: bool,
pub opened: bool,
pub pager_failed: bool,
pub watch_failed: bool,
pub sigchld: SigchldGuard,
pub watch: Option<PagerWatchGuard>,
pub pager_cmd: Option<Str>,
pub sink: OutSink,
}

pub(crate) fn lazy_sink_ensure(ls: &mut LazySink) {
if ls.opened || !ls.want_pager {
return;
}
ls.opened = true;
// Fall back to stdout if querying/resetting SIGCHLD failed (SIG_IGN/SA_NOCLDWAIT may remain).
let Some(sc) = sigchld_reset_if_ignored() else {
return;
};
let opened: OutSink = sink_open_pager(&ls.pager_cmd);
if matches!(opened.target, OutTarget::Pager) {
ls.sigchld = sc;
} else {
sigchld_restore(sc);
}
let prev: OutSink = std::mem::replace(&mut ls.sink, opened);
let _ = sink_close(prev);
}

/// Checks both the watcher's error pipe and `waitid` status, latching `ls.watch_failed` once a
/// watcher error is observed so callers never re-enter an unguarded blocking syscall.
pub(crate) fn lazy_sink_watch_check(ls: &mut LazySink) -> WatchCheck {
if ls.watch_failed {
return WatchCheck::WatcherFailed;
}
let (pid, err_rd) = match &ls.watch {
Some(w) => (w.pid, w.err_rd),
None => return WatchCheck::WatcherFailed,
};
if watch_err_signaled(err_rd) {
ls.watch_failed = true;
return WatchCheck::WatcherFailed;
}
let st: WatchCheck = sink_pid_status(pid);
if matches!(st, WatchCheck::WatcherFailed) {
ls.watch_failed = true;
}
st
}

/// Ensures `ls.watch` is running for `ls.sink`'s pager child. Returns `Ok(Some(pid))` for guarded
/// blocking `open`/`read`, `Ok(None)` when no real child pid exists, `Err(true)` if the pager
/// already exited, or `Err(false)` if starting/running the watcher failed (caller must fail closed).
pub(crate) fn lazy_sink_ensure_watch(ls: &mut LazySink) -> Result<Option<i32>, bool> {
if ls.watch_failed {
return Err(false);
}
let existing: Option<i32> = match &ls.watch {
Some(w) => Some(w.pid),
None => None,
};
if let Some(pid) = existing {
return match lazy_sink_watch_check(ls) {
WatchCheck::Alive => Ok(Some(pid)),
WatchCheck::PagerExited => Err(true),
WatchCheck::WatcherFailed => Err(false),
};
}
let Some(pid) = sink_pager_pid(&ls.sink) else {
return Err(true);
};
if pid <= 0 {
return Ok(None);
}
match sink_pid_status(pid) {
WatchCheck::PagerExited => return Err(true),
WatchCheck::WatcherFailed => {
ls.watch_failed = true;
return Err(false);
},
WatchCheck::Alive => {},
}
match pager_watch_start(pid) {
Some(w) => {
let prev: Option<PagerWatchGuard> = std::mem::replace(&mut ls.watch, Some(w));
pager_watch_stop_opt(prev);
Ok(Some(pid))
},
None => Err(sink_pid_exited(pid)),
}
}

/// Disables paging and closes/reaps any live pager before reading a TTY-backed descriptor (for the
/// TOCTOU case where a path turns into a TTY after startup probing), recording a non-zero exit.
pub(crate) fn lazy_sink_disable_pager(ls: &mut LazySink) {
ls.want_pager = false;
let held_watch: Option<PagerWatchGuard> = std::mem::replace(&mut ls.watch, None);
pager_watch_stop_opt(held_watch);
ls.watch_failed = false;
if matches!(ls.sink.target, OutTarget::Pager) {
let prev: OutSink = std::mem::replace(&mut ls.sink, sink_stdout());
if !sink_close(prev) {
ls.pager_failed = true;
}
sigchld_restore(ls.sigchld);
ls.sigchld = SigchldGuard::None;
ls.opened = false;
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum OpenInput {
Opened(i32),
PagerExited,
Failed,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadStep {
Bytes,
Eof,
PagerExited,
Failed,
}

pub(crate) fn open_cstr_cloexec_raw(cpath: CStr) -> Result<i32, Errno> {
rt::host::os::libc::open_cstr(cpath, rt::os::O_RDONLY | posix_o_noctty() | rt::os::O_CLOEXEC, 0)
}

/// Opens `os_path` using a single blocking `O_RDONLY | O_NOCTTY | O_CLOEXEC` call (preserving the
/// FIFO writer handshake even across a regular-to-FIFO TOCTOU swap). While a pager is active under
/// `PollPager`, ensures `ls.watch` is running so pager exit interrupts `open(2)` with `EINTR`
/// without a lost-wakeup window. Fails closed if the watcher cannot be installed.
pub(crate) fn open_input_fd(name: &str, os_path: &OsPath, ls: &mut LazySink, wait_mode: InputWait) -> OpenInput {
if matches!(ls.sink.target, OutTarget::Pager) && matches!(wait_mode, InputWait::PollPager) {
if sink_pager_exited(&ls.sink) {
return OpenInput::PagerExited;
}
{
let cpath: CStr = match rt::CStr::from_bytes(os_path.view_of()) { Ok(v) => v, Err(Malformed { .. }) => {
let err: IoError = rt::sys::io_of(libc::EINVAL, name);
report_error(&rt::text(&[&"'", &name, &"': ", &err.kind]));
return OpenInput::Failed;
}, };
match lazy_sink_ensure_watch(ls) {
Err(true) => return OpenInput::PagerExited,
Err(false) => {
report_error(&rt::text(&[&"'", &name, &"': cannot watch pager while opening input"]));
return OpenInput::Failed;
},
Ok(None) => {},
Ok(Some(_)) => {
loop {
match lazy_sink_watch_check(ls) {
WatchCheck::Alive => {},
WatchCheck::PagerExited => return OpenInput::PagerExited,
WatchCheck::WatcherFailed => {
report_error(&rt::text(&[&"'", &name, &"': cannot watch pager while opening input"]));
return OpenInput::Failed;
},
}
match open_cstr_cloexec_raw(cpath) {
Ok(raw_fd) => {
if fd_matches_watch_pipes(raw_fd, &ls.watch) {
close_raw_fd(raw_fd);
let err: IoError = rt::sys::io_of(libc::EBADF, name);
report_error(&rt::text(&[&"'", &name, &"': ", &err.kind]));
return OpenInput::Failed;
}
return OpenInput::Opened(raw_fd);
},
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) => {
let err: IoError = rt::sys::io_of(code, name);
report_error(&rt::text(&[&"'", &name, &"': ", &err.kind]));
return OpenInput::Failed;
},
}
}
},
}
}
}
let fd: Fd = match rt::sys::fs::open_os(os_path, OpenHow::Read) { Ok(v) => v, Err(IoError { kind, .. }) => {
report_error(&rt::text(&[&"'", &name, &"': ", &kind]));
return OpenInput::Failed;
}, };
OpenInput::Opened(rt::os::into_raw(fd))
}

/// Whether `raw_fd` currently has `O_NONBLOCK` set (so `SO_RCVTIMEO` timeouts on blocking sockets,
/// which also report `EAGAIN`, are preserved as read errors instead of being retried forever).
pub(crate) fn fd_is_nonblocking(raw_fd: i32) -> bool {
if raw_fd < 0 {
return false;
}
loop {
match rt::host::os::libc::fcntl(raw_fd, rt::os::F_GETFL, 0) {
Ok(flags) => return (flags & rt::os::O_NONBLOCK) != 0,
Err(Errno { code }) if code == libc::EINTR => {},
Err(_) => return false,
}
}
}

pub(crate) fn report_read_errno(name: &str, is_stdin: bool, code: i32) {
let err: IoError = rt::sys::io_of(code, name);
if is_stdin {
report_error(&rt::text(&[&"<stdin>: ", &err.kind]));
} else {
report_error(&rt::text(&[&"'", &name, &"': ", &err.kind]));
}
}

/// Polls `raw_fd` for readability up to `PAGER_WAIT_SLICE_MS`. Returns `false` on `EINTR` so
/// callers re-check their watcher before retrying; returns `true` immediately on readiness,
/// `POLLHUP`, `POLLNVAL`, or slice timeout, and after sleeping `PAGER_POKE_MS` on non-`EINTR`
/// errors or `POLLERR` without `POLLIN`.
pub(crate) fn poll_fd_in_slice(raw_fd: i32) -> bool {
let nfds: CNfds = rt::CNfds::from_u64(1);
let mut batch: PollBatch = rt::os::poll_batch(raw_fd, rt::os::POLLIN);
match rt::host::os::libc::poll(&mut batch, nfds, PAGER_WAIT_SLICE_MS) {
Err(Errno { code }) if code == libc::EINTR => false,
Err(_) => {
watch_sleep_ms(PAGER_POKE_MS);
true
},
Ok(n) if n > 0 && (batch.items[0].revents & rt::os::POLLERR) != 0 && (batch.items[0].revents & rt::os::POLLIN) == 0 => {
watch_sleep_ms(PAGER_POKE_MS);
true
},
Ok(_) => true,
}
}

/// Waits up to `PAGER_WAIT_SLICE_MS` for a nonblocking `raw_fd` to become readable, returning so
/// the caller re-checks `lazy_sink_watch_check` and retries `read(2)` (also letting a macOS
/// nonblocking FIFO whose writer closed without writing reach EOF on timeout).
pub(crate) fn wait_nonblock_slice(raw_fd: i32, ls: &mut LazySink) -> WatchCheck {
loop {
match lazy_sink_watch_check(ls) {
WatchCheck::Alive => {},
other => return other,
}
if !poll_fd_in_slice(raw_fd) {
continue;
}
return lazy_sink_watch_check(ls);
}
}

/// One raw `read(2)` guarded by `ls.watch`. Interrupting blocking `read(2)` directly covers FIFOs,
/// pipes, sockets, high descriptors (`>= 1024`), and blocking `S_IFREG` virtual files (such as
/// Linux `trace_pipe`), while avoiding Darwin `kqueue`/`poll` FIFO `EV_EOF` quirks, poll-to-read
/// races with concurrent readers, and per-chunk watcher setup. For inherited nonblocking
/// descriptors, `EAGAIN` (identical to `EWOULDBLOCK` on Linux and macOS) waits via `poll` in
/// bounded slices and retries. Reuses `raw_tmp`.
pub(crate) fn read_fd_guarded_once(name: &str, is_stdin: bool, raw_fd: i32, buf: &mut Bytes, raw_tmp: &mut Bytes, ls: &mut LazySink) -> ReadStep {
if (raw_tmp.len() as u64) < IO_BUF_CAP {
*raw_tmp = vec![0; IO_BUF_CAP as usize];
}
loop {
match lazy_sink_watch_check(ls) {
WatchCheck::Alive => {},
WatchCheck::PagerExited => return ReadStep::PagerExited,
WatchCheck::WatcherFailed => {
if is_stdin {
report_error("<stdin>: cannot watch pager while reading input");
} else {
report_error(&rt::text(&[&"'", &name, &"': cannot watch pager while reading input"]));
}
return ReadStep::Failed;
},
}
match rt::host::os::libc::read(raw_fd, &mut raw_tmp[..IO_BUF_CAP as usize]) {
Ok(0) => return ReadStep::Eof,
Ok(n) => {
rt::push_bytes(buf, &raw_tmp[..n as u64 as usize]);
return ReadStep::Bytes;
},
Err(Errno { code }) if code == libc::EINTR => {},
Err(Errno { code }) if code == libc::EAGAIN => {
if !fd_is_nonblocking(raw_fd) {
report_read_errno(name, is_stdin, code);
return ReadStep::Failed;
}
match wait_nonblock_slice(raw_fd, ls) {
WatchCheck::Alive => {},
WatchCheck::PagerExited => return ReadStep::PagerExited,
WatchCheck::WatcherFailed => {
if is_stdin {
report_error("<stdin>: cannot watch pager while reading input");
} else {
report_error(&rt::text(&[&"'", &name, &"': cannot watch pager while reading input"]));
}
return ReadStep::Failed;
},
}
},
Err(Errno { code }) => {
report_read_errno(name, is_stdin, code);
return ReadStep::Failed;
},
}
}
}

pub(crate) fn read_fd_step(name: &str, is_stdin: bool, raw_fd: i32, buf: &mut Bytes, raw_tmp: &mut Bytes, ls: &mut LazySink, wait_mode: InputWait) -> ReadStep {
if matches!(wait_mode, InputWait::PollPager) && matches!(ls.sink.target, OutTarget::Pager) {
match lazy_sink_ensure_watch(ls) {
Ok(Some(_)) => return read_fd_guarded_once(name, is_stdin, raw_fd, buf, raw_tmp, ls),
Ok(None) => {},
Err(true) => return ReadStep::PagerExited,
Err(false) => {
if is_stdin {
report_error("<stdin>: cannot watch pager while reading input");
} else {
report_error(&rt::text(&[&"'", &name, &"': cannot watch pager while reading input"]));
}
return ReadStep::Failed;
},
}
}
loop {
let res: Result<u64, IoError> = if is_stdin {
rt::sys::stdio::read_in(buf)
} else {
let borrowed: Fd = rt::os::from_raw(raw_fd);
let r: Result<u64, IoError> = rt::sys::fs::read_some(borrowed, buf);
let _ = rt::os::into_raw(borrowed);
r
};
match &res {
Ok(0) => return ReadStep::Eof,
Ok(_) => return ReadStep::Bytes,
Err(IoError { kind, .. }) => {
if matches!(*kind, IoKind::WouldBlock) {
let poll_fd: i32 = if is_stdin {
0
} else {
raw_fd
};
if matches!(wait_mode, InputWait::PollPager) && ls.want_pager && !matches!(ls.sink.target, OutTarget::Pager) && fd_is_nonblocking(poll_fd) {
let _ = poll_fd_in_slice(poll_fd);
continue;
}
}
if is_stdin {
report_error(&rt::text(&[&"<stdin>: ", &kind]));
} else {
report_error(&rt::text(&[&"'", &name, &"': ", &kind]));
}
return ReadStep::Failed;
},
}
}
}

/// Strict ASCII digits of an fd number: rejects signs, spaces, and values above `i32.MAX`.
pub(crate) fn parse_fd_digits(digits: &str) -> Option<i32> {
if digits.is_empty() {
return None;
}
let mut acc: u64 = 0;
let mut i: u64 = 0;
while i < digits.len() as u64 {
let b: u8 = digits.as_bytes()[i as usize];
if b < 48 || b > 57 {
return None;
}
let d: u64 = (b - 48) as u64;
if acc > (i32::MAX as u64 - d) / 10 {
return None;
}
acc = acc * 10 + d;
i += 1;
}
Some(acc as i32)
}

/// Parses POSIX per-process fd alias paths, normalizing redundant `/` and `.` segments.
/// `/proc/<pid>/fd/N` needs the caller's PID and is intentionally left to the caller.
pub(crate) fn parse_fd_alias_path(path: &str) -> Option<i32> {
if path.is_empty() || path.as_bytes()[0] != 47 {
return None;
}
if path.as_bytes()[path.len() - 1] == 47 {
return None;
}
let mut ends_dot: bool = false;
let mut s1 = "";
let mut s2 = "";
let mut s3 = "";
let mut s4 = "";
let mut count: u64 = 0;
let mut i: u64 = 1;
let mut start: u64 = 1;
while i <= path.len() as u64 {
let at_end: bool = i == path.len() as u64;
if at_end || path.as_bytes()[i as usize] == 47 {
if i > start {
let seg = &path[start as usize..i as usize];
ends_dot = (seg == ".");
if seg != "." {
count += 1;
if count == 1 {
s1 = seg;
} else if count == 2 {
s2 = seg;
} else if count == 3 {
s3 = seg;
} else if count == 4 {
s4 = seg;
} else {
return None;
}
}
}
start = i + 1;
}
i += 1;
}
if ends_dot {
return None;
}
if count == 2 && s1 == "dev" {
if s2 == "stdin" {
return Some(0);
}
if s2 == "stdout" {
return Some(1);
}
if s2 == "stderr" {
return Some(2);
}
}
if count == 3 && s1 == "dev" && s2 == "fd" {
return parse_fd_digits(s3);
}
if count == 4 && s1 == "proc" && s3 == "fd" && (s2 == "self" || s2 == "thread-self") {
return parse_fd_digits(s4);
}
None
}

pub(crate) fn is_stdin_alias_path(path: &str) -> bool {
parse_fd_alias_path(path) == Some(0)
}

pub(crate) fn is_tty_path_operand(os_path: &OsPath) -> bool {
let Some(st) = rt::sys::fs::stat_follow_os(os_path).ok() else {
return false;
};
if !matches!(st.kind, FileKind::Other) {
return false;
}
if (st.mode & POSIX_S_IFMT) != POSIX_S_IFCHR {
return false;
}
let flags: i32 = rt::os::O_RDONLY | rt::os::O_NONBLOCK | posix_o_noctty() | rt::os::O_CLOEXEC;
{
let Some(cpath) = rt::CStr::from_bytes(os_path.view_of()).ok() else {
return false;
};
let raw_fd: i32 = loop {
match rt::host::os::libc::open_cstr(cpath, flags, 0) {
Ok(fd) => break fd,
Err(Errno { code }) if code == libc::EINTR => {},
Err(_) => return false,
}
};
let is_t: bool = rt::sys::stdio::is_tty(raw_fd);
close_raw_fd(raw_fd);
is_t
}
}

pub(crate) fn has_tty_path_input(cfg: &Config) -> bool {
for inp in cfg.inputs.iter() {
if !inp.is_stdin && is_tty_path_operand(&inp.os_path) {
return true;
}
}
false
}

pub(crate) fn should_page_inputs(cfg: &Config, env: TermEnv, stdin_tty: bool) -> bool {
if !should_page(cfg, env) {
return false;
}
if stdin_tty {
for inp in cfg.inputs.iter() {
if inp.is_stdin || is_stdin_alias_path(&inp.path) {
return false;
}
}
}
true
}

pub fn main() -> u8 {
{
let sigpipe: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let raw_args: Vec<Bytes> = rt::os::args_bytes();
let code: u8 = exec_raw_words_in(&raw_args, InputWait::PollPager);
match sigpipe {
Some(g) => g.restore(),
None => {},
}
code
}
}

pub(crate) fn exec_raw_words(raw_words: &Vec<Bytes>) -> u8 {
exec_raw_words_in(raw_words, InputWait::Direct)
}

pub(crate) fn exec_raw_words_in(raw_words: &Vec<Bytes>, wait_mode: InputWait) -> u8 {
let action: CliAction = match parse_cli_args(raw_words) { Ok(v) => v, Err(Fault::Usage(msg)) => {
report_error(&rt::text(&[&msg]));
return 2;
}, Err(Fault::UnknownTheme(name)) => {
report_error(&rt::text(&[&"unknown theme '", &name, &"'"]));
return 1;
}, Err(Fault::UnknownLang(name)) => {
report_error(&rt::text(&[&"unknown language '", &name, &"'"]));
return 1;
}, };
match &action {
CliAction::Help(text) => write_stdout_text(text),
CliAction::Version => write_stdout_text(&rt::text(&[&VERSION, &"\n"])),
CliAction::ListLanguages => write_stdout_text(&format_language_list()),
CliAction::ListThemes => write_stdout_text(&rt::text(&[&format_theme_list(), &"\n"])),
CliAction::Run(c) => run_config(c, wait_mode),
}
}

/// Writes `text` to standard output: `0` on success and on a closed pipe, `1` on any other failure.
pub(crate) fn write_stdout_text(text: &str) -> u8 {
match 'try_12: {
let _wrote: bool = match rt::sys::stdio::write_out_or_broken_pipe(text.as_bytes()) { Ok(v) => v, Err(e) => break 'try_12 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { kind, .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"[hbat error]: <stdout>: ", &kind]));
1
}, }
}

pub(crate) fn report_error(msg: &str) {
rt::sys::stdio::eprintln(&rt::text(&[&"[hbat error]: ", &msg]));
}

/// Resolves `--language` / `BAT_LANGUAGE` once, so every input shares one forced language.
pub(crate) fn resolve_forced_lang(language: &Option<Str>) -> Result<Option<Lang>, Fault> {
let Some(raw) = language else {
return Ok(None);
};
Ok(Some(parse_lang_name(raw)?))
}

/// Whether decorations are written. `--decorations=always` and `--decorations=never` decide
/// outright; on `auto` a plain run stays undecorated even on a terminal, so `-p`/`-pp` output
/// keeps its raw bytes (no auto-wrap, `can_passthrough` and `render_can_fast_plain` intact).
/// Otherwise decorations follow the terminal, except that `-n`/`--number` (the `cat -n` alias)
/// also numbers a pipe. An explicit `--style` does not: `bat file | cat` and
/// `bat --style=full file | cat` both print raw bytes, so only the number alias decorates a pipe.
pub fn resolve_deco_enabled(cfg: &Config, env: TermEnv) -> bool {
match cfg.decorations {
DecoWhen::Always => true,
DecoWhen::Never => false,
DecoWhen::Auto => if cfg.plain_count > 0 {
false
} else {
env.stdout_tty || cfg.number_from_cli
},
}
}

/// The whole run: one sink, one set of buffers, one `RenderOpts` per input, and the two paths an
/// input can take (raw pass-through, or read and render).
pub(crate) fn run_config(cfg: &Config, wait_mode: InputWait) -> u8 {
let env: TermEnv = detect_term_env();
let width: u64 = resolve_width(env, cfg);
let color_enabled = cfg.color.is_enabled(1);
let deco_enabled: bool = resolve_deco_enabled(cfg, env);
let palette: ThemePalette = match resolve_theme(&cfg.theme) { Ok(v) => v, Err(Fault::UnknownTheme(name)) => {
report_error(&rt::text(&[&"unknown theme '", &name, &"'"]));
return 1;
}, Err(_) => {
report_error("cannot resolve the theme");
return 1;
}, };
let forced_lang: Option<Lang> = match resolve_forced_lang(&cfg.language) { Ok(v) => v, Err(Fault::UnknownLang(name)) => {
report_error(&rt::text(&[&"unknown language '", &name, &"'"]));
return 1;
}, Err(_) => {
report_error("cannot resolve the language");
return 1;
}, };
let check_closed_fds: bool = matches!(wait_mode, InputWait::PollPager);
let stdin_closed: bool = check_closed_fds && fd_is_closed(0);
// Snapshot closed stdin and numeric fd-alias operands before any internal descriptor (pager
// pipe, signalfd, wakeup pipe) can reuse their numbers.
let mut closed_inputs: Vec<bool> = Vec::with_capacity(cfg.inputs.len());
for inp in cfg.inputs.iter() {
let is_closed: bool = if !check_closed_fds {
false
} else if inp.is_stdin {
stdin_closed
} else {
match parse_fd_alias_path(&inp.path) {
Some(fd) => fd_is_closed(fd),
None => false,
}
};
closed_inputs.push(is_closed);
}
let stdin_tty: bool = !stdin_closed && rt::sys::stdio::is_tty(0);
let base_page: bool = should_page_inputs(cfg, env, stdin_tty);
let want_pager: bool = base_page && !has_tty_path_input(cfg);
let mut ls: LazySink = LazySink { want_pager, opened: false, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: cfg.pager.clone(), sink: sink_stdout() };
let mut out: Bytes = Bytes::with_capacity((IO_BUF_CAP + 8192) as usize);
let mut in_buf: Bytes = Bytes::with_capacity(IO_BUF_CAP as usize);
let mut raw_tmp: Bytes = Bytes::new();
let mut scratch: Bytes = if color_enabled || deco_enabled {
vec![0; SCRATCH_CAP as usize]
} else {
Bytes::new()
};
let sgr: ThemeSgr = if color_enabled {
bake_theme_sgr(palette, env.color_depth)
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let mut spans: Vec<TokenSpan> = Vec::with_capacity(256);
let n_inputs: u64 = cfg.inputs.len() as u64;
let mut had_error: bool = false;
let mut idx: u64 = 0;
let mut printed_files: u64 = 0;
while idx < n_inputs {
out.clear();
let inp = &cfg.inputs[idx as usize];
if closed_inputs[idx as usize] {
let label: &str = if inp.is_stdin {
"<stdin>"
} else {
&inp.path
};
let err: IoError = rt::sys::io_of(libc::EBADF, label);
if inp.is_stdin {
report_error(&rt::text(&[&"<stdin>: ", &err.kind]));
} else {
report_error(&rt::text(&[&"'", &inp.path, &"': ", &err.kind]));
}
had_error = true;
idx += 1;
continue;
}
let display_name: &str = if idx < cfg.file_names.len() as u64 {
&cfg.file_names[idx as usize]
} else if inp.is_stdin {
"STDIN"
} else {
&inp.path
};
let mut opts: RenderOpts = RenderOpts { lang: Lang::Plaintext, color_enabled, color_depth: env.color_depth, deco_enabled, style: cfg.style, palette, term_width: width, show_all: cfg.show_all, show_all_notation: cfg.show_all_notation, tabs: cfg.tabs, wrap: cfg.wrap, squeeze_blank: cfg.squeeze_blank, squeeze_limit: cfg.squeeze_limit, strip_ansi: cfg.strip_ansi, diff_only: cfg.diff_only, is_tty: env.stdout_tty, diff_context: cfg.diff_context, file_index: printed_files, file_size: None };
// Raw pipes bypass language detection. Auto stripping applies only once a grammar
// has been selected for rendering; --strip-ansi=always forces that path.
let plain: bool = can_passthrough(opts, &cfg.ranges, &cfg.highlight_lines);
let outcome: FileOutcome = if plain {
passthrough_file(inp, &mut in_buf, &mut raw_tmp, &mut ls, wait_mode)
} else {
render_file(inp, display_name, &mut opts, forced_lang, cfg, &sgr, &mut in_buf, &mut raw_tmp, &mut out, &mut scratch, &mut spans, &mut ls, wait_mode)
};
if matches!(outcome, FileOutcome::SinkFailed) {
had_error = true;
break;
}
if matches!(outcome, FileOutcome::BrokenPipe) {
break;
}
if matches!(outcome, FileOutcome::PagerExited) {
break;
}
if matches!(outcome, FileOutcome::Failed) {
had_error = true;
}
if matches!(outcome, FileOutcome::Printed) {
printed_files += 1;
}
idx += 1;
}
let LazySink { sink, sigchld, watch, pager_failed, .. } = ls;
pager_watch_stop_opt(watch);
let closed: bool = sink_close(sink);
sigchld_restore(sigchld);
if had_error || pager_failed || !closed {
1
} else {
0
}
}

/// The stat of a file operand named `name`, or `None` after reporting it: an unreadable path
/// and a directory fail the same way in the pass-through and render paths.
pub(crate) fn stat_input(name: &str, os_path: &OsPath) -> Option<Stat> {
let st: Stat = match rt::sys::fs::stat_os(os_path) { Ok(v) => v, Err(IoError { kind, .. }) => {
report_error(&rt::text(&[&"'", &name, &"': ", &kind]));
return None;
}, };
if matches!(st.kind, FileKind::Dir) {
report_error(&rt::text(&[&"'", &name, &"' is a directory"]));
return None;
}
Some(st)
}

/// The read-only mapping of a large regular file, or `None` when the file is short, is not a
/// regular file at all (a device or a pipe must be read, never mapped) or the host refuses the
/// mapping. The caller owns the mapping and closes it.
pub(crate) fn map_regular(os_path: &OsPath, st: Stat) -> Option<ReadMap> {
if !matches!(st.kind, FileKind::File) || st.len < MMAP_MIN_LEN {
return None;
}
rt::sys::fs::mmap_ro_os(os_path).ok()
}

/// Streams one input that needs no decoration straight to the sink: a large regular file goes out
/// of its read-only mapping, anything else through `in_buf`, so a 100 MB file crosses at
/// file-copy speed with no full-file buffering and no highlighting.
pub(crate) fn passthrough_file(inp: &InputSpec, in_buf: &mut Bytes, raw_tmp: &mut Bytes, ls: &mut LazySink, wait_mode: InputWait) -> FileOutcome {
if inp.is_stdin {
loop {
in_buf.clear();
match read_fd_step("<stdin>", true, 0, in_buf, raw_tmp, ls, wait_mode) {
ReadStep::Bytes => {},
ReadStep::Eof => return FileOutcome::Done,
ReadStep::PagerExited => return FileOutcome::PagerExited,
ReadStep::Failed => return FileOutcome::Failed,
}
lazy_sink_ensure(ls);
let wrote: Result<(), SinkErr> = sink_write(&mut ls.sink, in_buf);
match wrote {
Ok(_) => {},
Err(SinkErr::BrokenPipe) => return FileOutcome::BrokenPipe,
Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
report_error("<stdin>: cannot write the output");
return FileOutcome::SinkFailed;
},
}
}
}
let os_path: OsPath = inp.os_path.clone();
let st: Stat = match stat_input(&inp.path, &os_path) {
Some(s) => s,
None => return FileOutcome::Failed,
};
// A large regular file streams straight out of the read-only mapping: the page cache is the
// only copy, so the kernel never fills a user buffer. Pseudo-files, pipes and short reads keep
// the `read` loop below.
let map_res: Option<ReadMap> = map_regular(&os_path, st);
match map_res {
Some(m) => {
let mapped: ReadMap = m;
let data = mapped.view_of();
if !data.is_empty() {
lazy_sink_ensure(ls);
}
let mapped_outcome: FileOutcome = match 'try_16: {
match stream_mapped(data, &mut ls.sink) { Ok(v) => v, Err(e) => break 'try_16 Err(e) };
Ok(FileOutcome::Done)
} { Ok(v) => v, Err(SinkErr::BrokenPipe) => FileOutcome::BrokenPipe, Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
report_error(&rt::text(&[&"'", &inp.path, &"': cannot write the output"]));
FileOutcome::SinkFailed
}, };
close_map(mapped);
return mapped_outcome;
},
None => {},
}
let raw_fd: i32 = match open_input_fd(&inp.path, &os_path, ls, wait_mode) {
OpenInput::Opened(r) => r,
OpenInput::PagerExited => return FileOutcome::PagerExited,
OpenInput::Failed => return FileOutcome::Failed,
};
if (ls.want_pager || matches!(ls.sink.target, OutTarget::Pager)) && rt::sys::stdio::is_tty(raw_fd) {
lazy_sink_disable_pager(ls);
}
let outcome: FileOutcome = loop {
in_buf.clear();
match read_fd_step(&inp.path, false, raw_fd, in_buf, raw_tmp, ls, wait_mode) {
ReadStep::Bytes => {},
ReadStep::Eof => break FileOutcome::Done,
ReadStep::PagerExited => break FileOutcome::PagerExited,
ReadStep::Failed => break FileOutcome::Failed,
}
lazy_sink_ensure(ls);
let wrote: Result<(), SinkErr> = sink_write(&mut ls.sink, in_buf);
match wrote {
Ok(_) => {},
Err(SinkErr::BrokenPipe) => break FileOutcome::BrokenPipe,
Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
report_error(&rt::text(&[&"'", &inp.path, &"': cannot write the output"]));
break FileOutcome::SinkFailed;
},
}
};
rt::sys::close_quiet(rt::os::from_raw(raw_fd));
outcome
}

/// Writes a read-only mapping to `sink` in `MMAP_CHUNK` slices: the page cache is the only copy,
/// so a pass-through never fills a user buffer, and a closed reader only stops the stream.
pub(crate) fn stream_mapped(data: &[u8], sink: &mut OutSink) -> Result<(), SinkErr> {
let mut at: u64 = 0;
while at < data.len() as u64 {
let take: u64 = if data.len() as u64 - at > MMAP_CHUNK {
MMAP_CHUNK
} else {
data.len() as u64 - at
};
sink_write(sink, &data[at as usize..(at + take) as usize])?;
at += take;
}
Ok(())
}

/// Reads one input that needs highlighting, decoration or transformation, then renders it. Large
/// regular files are mapped read-only (the page cache is the buffer) and fall back to a `read`
/// when the host refuses the mapping.
pub(crate) fn render_file(inp: &InputSpec, display_name: &str, opts: &mut RenderOpts, forced_lang: Option<Lang>, cfg: &Config, sgr: &ThemeSgr, in_buf: &mut Bytes, raw_tmp: &mut Bytes, out: &mut Bytes, scratch: &mut Bytes, spans: &mut Vec<TokenSpan>, ls: &mut LazySink, wait_mode: InputWait) -> FileOutcome {
if inp.is_stdin {
in_buf.clear();
loop {
match read_fd_step("<stdin>", true, 0, in_buf, raw_tmp, ls, wait_mode) {
ReadStep::Bytes => {},
ReadStep::Eof => break,
ReadStep::PagerExited => return FileOutcome::PagerExited,
ReadStep::Failed => return FileOutcome::Failed,
}
}
opts.file_size = None;
return render_loaded(in_buf, display_name, opts, inp, forced_lang, cfg, sgr, out, scratch, spans, ls);
}
let os_path: OsPath = inp.os_path.clone();
let st: Stat = match stat_input(&inp.path, &os_path) {
Some(s) => s,
None => return FileOutcome::Failed,
};
opts.file_size = Some(st.len);
let map_res: Option<ReadMap> = map_regular(&os_path, st);
match map_res {
Some(m) => {
let mapped: ReadMap = m;
let data = mapped.view_of();
let outcome: FileOutcome = render_loaded(data, display_name, opts, inp, forced_lang, cfg, sgr, out, scratch, spans, ls);
close_map(mapped);
return outcome;
},
None => {},
}
let raw_fd: i32 = match open_input_fd(&inp.path, &os_path, ls, wait_mode) {
OpenInput::Opened(r) => r,
OpenInput::PagerExited => return FileOutcome::PagerExited,
OpenInput::Failed => return FileOutcome::Failed,
};
let is_tty_fd: bool = (ls.want_pager || matches!(ls.sink.target, OutTarget::Pager)) && rt::sys::stdio::is_tty(raw_fd);
if is_tty_fd {
lazy_sink_disable_pager(ls);
}
in_buf.clear();
if matches!(st.kind, FileKind::File) && !is_tty_fd && st.len > 0 && st.len < u64::MAX - READ_HEADROOM {
bytes_reserve(in_buf, st.len + READ_HEADROOM);
}
let read_outcome: Option<FileOutcome> = loop {
match read_fd_step(&inp.path, false, raw_fd, in_buf, raw_tmp, ls, wait_mode) {
ReadStep::Bytes => {},
ReadStep::Eof => break None,
ReadStep::PagerExited => break Some(FileOutcome::PagerExited),
ReadStep::Failed => break Some(FileOutcome::Failed),
}
};
rt::sys::close_quiet(rt::os::from_raw(raw_fd));
if let Some(early) = read_outcome {
return early;
}
render_loaded(in_buf, display_name, opts, inp, forced_lang, cfg, sgr, out, scratch, spans, ls)
}

/// Releases a read-only mapping once its bytes have been rendered; a failed unmap changes no output.
pub(crate) fn close_map(mapped: ReadMap) {
let _ok: bool = match 'try_21: {
match rt::ReadMap::close(mapped) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
}

/// Detects the language, folds git index-to-worktree changes into the gutter (or `--diff` ranges),
/// and renders the bytes already in hand.
pub(crate) fn render_loaded(data: &[u8], display_name: &str, opts: &mut RenderOpts, inp: &InputSpec, forced_lang: Option<Lang>, cfg: &Config, sgr: &ThemeSgr, out: &mut Bytes, scratch: &mut Bytes, spans: &mut Vec<TokenSpan>, ls: &mut LazySink) -> FileOutcome {
opts.lang = match forced_lang {
Some(l) => l,
None => match detect_lang_by_name(display_name) {
Some(l) => l,
None => {
let eol: u64 = rt::bytes::find_byte(data, 0, data.len() as u64, b'\n');
detect_lang(display_name, if eol < data.len() as u64 {
&data[..eol as usize]
} else {
data
})
},
},
};
let want_changes: bool = !inp.is_stdin && ((opts.deco_enabled && opts.style.changes) || opts.diff_only);
if want_changes && sink_pager_exited(&ls.sink) {
return FileOutcome::PagerExited;
}
let changes: Vec<ChangeKind> = if want_changes {
match inp.os_path.to_str().ok() {
Some(utf8_path) => compute_git_changes(&utf8_path),
None => Vec::new(),
}
} else {
Vec::new()
};
if ls.want_pager && !ls.opened {
let mut probe: OutSink = sink_probe();
let probe_res: Result<bool, SinkErr> = render_bytes(data, display_name, *opts, sgr, &cfg.ranges, &cfg.highlight_lines, &changes, out, scratch, spans, &mut probe);
let buffered: Bytes = sink_into_probe(probe);
match probe_res {
Ok(_) => {
if buffered.is_empty() {
return FileOutcome::Done;
}
lazy_sink_ensure(ls);
return match 'try_22: {
match sink_write(&mut ls.sink, &buffered) { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(FileOutcome::Printed)
} { Ok(v) => v, Err(SinkErr::BrokenPipe) => FileOutcome::BrokenPipe, Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
report_error("cannot write the output");
FileOutcome::SinkFailed
}, };
},
Err(SinkErr::ProbeOverflow) => {
out.clear();
spans.clear();
lazy_sink_ensure(ls);
},
Err(SinkErr::BrokenPipe) => return FileOutcome::BrokenPipe,
Err(SinkErr::Io) => {
report_error("cannot write the output");
return FileOutcome::SinkFailed;
},
}
}
match 'try_23: {
let printed = match render_bytes(data, display_name, *opts, sgr, &cfg.ranges, &cfg.highlight_lines, &changes, out, scratch, spans, &mut ls.sink) { Ok(v) => v, Err(e) => break 'try_23 Err(e) };
Ok(if printed {
FileOutcome::Printed
} else {
FileOutcome::Done
})
} { Ok(v) => v, Err(SinkErr::BrokenPipe) => FileOutcome::BrokenPipe, Err(SinkErr::Io | SinkErr::ProbeOverflow) => {
report_error("cannot write the output");
FileOutcome::SinkFailed
}, }
}

/// `--diff`'s effective ranges: each changed line widened by `context` on both sides and merged
/// with any range it touches, clamped to the file's `lines`.
pub fn diff_ranges(changes: &[ChangeKind], context: u64, lines: u64) -> Vec<LineRange> {
let mut ranges: Vec<LineRange> = Vec::new();
if lines == 0 {
return ranges;
}
let n: u64 = changes.len() as u64;
let mut start: u64 = 0;
let mut end: u64 = 0;
let mut i: u64 = 0;
while i < n {
if matches!(changes[i as usize], ChangeKind::None) {
i += 1;
} else {
// The change table is 1-based: `changes[line]` is the kind of 1-based line `line`.
let line: u64 = i;
i += 1;
if line <= lines {
let lo: u64 = if line > context {
line - context
} else {
1
};
let hi: u64 = if context > lines - line {
lines
} else {
line + context
};
if start == 0 {
start = lo;
end = hi;
} else if end == u64::MAX || lo <= end + 1 {
if hi > end {
end = hi;
}
} else {
ranges.push(LineRange { start, end: clamp_line(end, lines) });
start = lo;
end = hi;
}
}
}
}
if start > 0 {
ranges.push(LineRange { start, end: clamp_line(end, lines) });
}
ranges
}

pub(crate) fn clamp_line(n: u64, lines: u64) -> u64 {
if n > lines {
lines
} else {
n
}
}
