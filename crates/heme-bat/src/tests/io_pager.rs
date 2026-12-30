//! `apps/bbat/io_pager_tests.blood`.
use crate::*;
#[allow(unused_imports)]
use crate::tests_bbat_cli_render::*;
#[allow(unused_imports)]
use crate::tests_bbat_lex::*;
#[allow(unused_imports)]
use crate::tests_cli_path_fidelity::*;
#[allow(unused_imports)]
use crate::tests_detect_git::*;

pub(crate) fn pt_read_trimmed(path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
let text: Str = rt::sys::fs::read_text(path)?;
Ok(Str::from(text.trim_ascii()))
}

pub(crate) fn pt_redirect_fd(target_fd: i32, path: &str) -> bool {
match 'try_1: {
let fd: Fd = match rt::sys::fs::open(path, OpenHow::Truncate) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
let raw: i32 = rt::os::into_raw(fd);
if raw == target_fd {
let cleared: Result<i32, Errno> = rt::host::os::libc::fcntl(raw, rt::os::F_SETFD, 0);
return matches!(cleared, Ok(_));
}
let dup_ok: bool = loop {
let got: Attempt<i32> = match 'try_3: {
Ok(Attempt::Done(match rt::host::test::trap_child::dup2(raw, target_fd) { Ok(v) => v, Err(e) => break 'try_3 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => rt::os::interrupted::<i32>(code), };
match got {
Attempt::Done(..) => break true,
Attempt::Again => {},
Attempt::Err(..) => break false,
}
};
rt::sys::fs::close_quiet(rt::os::from_raw(raw));
Ok(dup_ok)
} { Ok(v) => v, Err(IoError { .. }) => false, }
}

/// POSIX shell snippet that writes the shell's own process-group ID (or empty when neither `ps`
/// nor `/proc/$$/stat` is available) to `dest`.
pub(crate) fn pt_pgid_probe(dest: &str) -> Str {
let q: Str = rt::os::shell_quote(dest);
let mut body: Str = Str::from(r#"if p=$(PATH=/usr/bin:/bin ps -o pgid= -p "$$" 2>/dev/null) && [ -n "$p" ]; then printf '%s\n' "$p" > "#);
body.push_str(&q);
body.push_str(r#"; elif [ -r /proc/$$/stat ] && IFS= read -r s < /proc/$$/stat; then s=${s##*) }; set -- $s; printf '%s\n' "$3" > "#);
body.push_str(&q);
body.push_str("; fi\n");
body
}

pub(crate) fn pt_child_pgrp_and_stdout(root: &str) -> i32 {
let caller_file: Str = rt::text(&[&root, &"/caller.pgid"]);
let child_file: Str = rt::text(&[&root, &"/child.pgid"]);
let out_file: Str = rt::text(&[&root, &"/stdout.txt"]);
let err_file: Str = rt::text(&[&root, &"/stderr.txt"]);
let script: Str = rt::text(&[&root, &"/pager.sh"]);
let caller_script: Str = rt::text(&[&root, &"/caller.sh"]);
if !pt_redirect_fd(1, &out_file) || !pt_redirect_fd(2, &err_file) {
return 2;
}
let wrote: bool = match 'try_4: {
match rt::sys::write_text(&caller_script, &pt_pgid_probe(&caller_file)) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
let mut p_body: Str = pt_pgid_probe(&child_file);
p_body.push_str("printf 'err-ok\\n' >&2\nPATH=/usr/bin:/bin cat\n");
match rt::sys::write_text(&script, &p_body) { Ok(v) => v, Err(e) => break 'try_4 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !wrote {
return 3;
}
let mut caller_cmd: Command = rt::sys::command("/bin/sh");
caller_cmd.args.push(caller_script);
caller_cmd.stdout = Stream::Null;
caller_cmd.stderr = Stream::Null;
let caller_ok: bool = match 'try_5: {
let _ = match rt::sys::process::run(&caller_cmd) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
Ok(true)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. })) => false, Err(rt::OneOf2::B(Nonzero { .. })) => false, };
if !caller_ok {
return 4;
}
let mut sink: OutSink = sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &script])));
if !matches!(sink.target, OutTarget::Pager) {
let _ = sink_close(sink);
return 5;
}
let write_res: Result<(), SinkErr> = sink_write(&mut sink, b"hello pager\n");
if !matches!(write_res, Ok(_)) {
let _ = sink_close(sink);
return 6;
}
if !sink_close(sink) {
return 7;
}
0
}

pub(crate) fn pt_child_broken_pipe(root: &str) -> i32 {
rt::sys::process::ignore_sigpipe();
let script: Str = rt::text(&[&root, &"/exit.sh"]);
let wrote: bool = match 'try_6: {
match rt::sys::write_text(&script, "exit 0\n") { Ok(v) => v, Err(e) => break 'try_6 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !wrote {
return 2;
}
let mut sink: OutSink = sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &script])));
if !matches!(sink.target, OutTarget::Pager) {
let _ = sink_close(sink);
return 3;
}
let chunk: Bytes = vec![0; 65_536];
let mut hit_broken: bool = false;
for _ in 0u64..64 {
let res: Result<(), SinkErr> = sink_write(&mut sink, &chunk);
if matches!(res, Err(SinkErr::BrokenPipe)) {
hit_broken = true;
break;
} else if matches!(res, Err(_)) {
break;
}
}
let closed_ok: bool = sink_close(sink);
if !hit_broken {
return 4;
}
if !closed_ok {
return 5;
}
0
}

#[test]
fn pager_command_inherits_stdout_and_stderr_and_keeps_caller_process_group() {
rt::testing::check(|| {
{
let _layer_8 = rt::sys::env::Test::provide();
let _layer_9 = rt::sys::SystemFs::provide();

rt::sys::env::Test::set("PATH", "/bin:/usr/bin");
let Some(cmd) = pager_command(&Some(Str::lit("sh -c true"))) else {
assert!(false);
return Ok(());
};
assert!(matches!(cmd.stdout, Stream::Inherit));
assert!(matches!(cmd.stderr, Stream::Inherit));
let opts: SpawnOptions = pager_spawn_options(&cmd);
assert!(matches!(opts.stdin, StdinMode::Pipe));
assert!(matches!(opts.stdout, Stream::Inherit));
assert!(matches!(opts.stderr, Stream::Inherit));
assert!(!opts.own_group);
assert!(!opts.reset_sigpipe);
assert!(!opts.detached);
Ok(())
}
});
}

#[test]
fn sink_open_pager_shares_caller_process_group_and_inherits_redirected_stdio() {
rt::testing::check(|| {
{
let _layer_10 = rt::sys::SystemFs::provide();
let _layer_11 = rt::sys::env::Test::provide();
let _layer_12 = rt::sys::SystemProcess::provide();
let _layer_13 = rt::sys::signals::Live::provide();
let _layer_14 = rt::sys::SystemStdio::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
// `pager_command` splits on whitespace, so skip if the host temp root contains spaces.
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
rt::host::sys::proc_sys::_exit(pt_child_pgrp_and_stdout(&root));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
assert_eq!(&*rt::sys::fs::read_text(&rt::text(&[&root, &"/stdout.txt"]))?, "hello pager\n");
assert_eq!(&*rt::sys::fs::read_text(&rt::text(&[&root, &"/stderr.txt"]))?, "err-ok\n");
assert!(rt::sys::fs::exists(&rt::text(&[&root, &"/caller.pgid"]))?);
assert!(rt::sys::fs::exists(&rt::text(&[&root, &"/child.pgid"]))?);
let caller_pgid: Str = pt_read_trimmed(&rt::text(&[&root, &"/caller.pgid"]))?;
let child_pgid: Str = pt_read_trimmed(&rt::text(&[&root, &"/child.pgid"]))?;
assert!(!caller_pgid.is_empty() && child_pgid == caller_pgid);
Ok(())
}
});
}

#[test]
fn sink_open_pager_maps_broken_pipe_and_closes_pager_cleanly() {
rt::testing::check(|| {
{
let _layer_15 = rt::sys::SystemFs::provide();
let _layer_16 = rt::sys::env::Test::provide();
let _layer_17 = rt::sys::SystemProcess::provide();
let _layer_18 = rt::sys::signals::Live::provide();
let _layer_19 = rt::sys::SystemStdio::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-epipe")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
rt::host::sys::proc_sys::_exit(pt_child_broken_pipe(&root));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

pub(crate) fn pt_wait_file(path: &str, limit_ms: u64) -> bool {
let mut waited: u64 = 0;
while waited < limit_ms {
if rt::sys::fs::exists(path).unwrap_or(false) {
return true;
}
rt::sys::clock::sleep(rt::Duration { ns: 10 * 1_000_000 });
waited += 10;
}
false
}

pub(crate) fn pt_sig_handler(sig: i32) -> u64 {
if cfg!(target_os = "macos") {
let mut cur: DarwinSigaction = DarwinSigaction { handler: 99, mask: 0, flags: 0 };
// SAFETY: it only asks.
let _ = unsafe { rt::host::sys::proc_sys::darwin_sigaction(sig, None, &mut cur) }.unwrap_or_else(|_| -1);
return cur.handler;
} else if cfg!(target_os = "linux") {
let mut cur: LinuxSigaction = LinuxSigaction { handler: 99, mask: [0u64; 16], flags: 0, pad: 0, restorer: 0 };
// SAFETY: it only asks.
let _ = unsafe { rt::host::sys::proc_sys::linux_sigaction(sig, None, &mut cur) }.unwrap_or_else(|_| -1);
return cur.handler;
}
0
}

pub(crate) fn pt_sig_is_blocked(sig: i32) -> Option<bool> {
let mut empty: SigSet = SigSet { words: [0u64; 16] };
let mut cur: SigSet = SigSet { words: [0u64; 16] };
if rt::host::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut empty, &mut cur) != 0 {
return None;
}
let bit: u64 = 1u64 << (sig - 1) as u64;
Some((cur.words[0] & bit) != 0)
}

pub(crate) fn pt_child_survives_sigint(root: &str) -> i32 {
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGINT, rt::os::SIG_DFL);
let mut int_set: SigSet = SigSet { words: [0u64; 16] };
int_set.words[0] = 1u64 << (rt::os::SIGINT - 1) as u64;
let mut prev_mask: SigSet = SigSet { words: [0u64; 16] };
if rt::host::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut int_set, &mut prev_mask) != 0 {
return 10;
}
let ready: Str = rt::text(&[&root, &"/ready"]);
let go: Str = rt::text(&[&root, &"/go"]);
let got_int: Str = rt::text(&[&root, &"/got_int"]);
let pager_ready: Str = rt::text(&[&root, &"/pager_ready"]);
let script: Str = rt::text(&[&root, &"/cat_sink.sh"]);
let wrote: bool = match 'try_21: {
let mut body: Str = rt::text(&[&"trap 'printf got > ", &rt::os::shell_quote(&got_int), &"' INT\nprintf 1 > ", &rt::os::shell_quote(&pager_ready), &"\nn=0; while [ ! -f ", &rt::os::shell_quote(&go), &" ] && "]);
body.push_str(r#"[ "$n" -lt 250 ]; do PATH=/usr/bin:/bin sleep 0.02; n=$((n+1)); done"#);
body.push_str("\n");
match rt::sys::write_text(&script, &body) { Ok(v) => v, Err(e) => break 'try_21 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !wrote {
return 2;
}
let sink: OutSink = sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &script])));
if !matches!(sink.target, OutTarget::Pager) {
let _ = sink_close(sink);
return 3;
}
if !pt_wait_file(&pager_ready, 5000) {
let _ = sink_close(sink);
return 6;
}
let pager_pid: i32 = sink_pager_pid(&sink).unwrap_or(0);
if pager_pid <= 0 || rt::host::sys::proc_sys::kill(pager_pid, rt::os::SIGINT) != 0 {
let _ = sink_close(sink);
return 7;
}
let got_child_int: bool = pt_wait_file(&got_int, 5000);
let signaled: bool = match 'try_22: {
match rt::sys::write_text(&ready, "1") { Ok(v) => v, Err(e) => break 'try_22 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { .. }) => false, };
let waited: bool = signaled && pt_wait_file(&go, 5000);
let ok: bool = sink_close(sink);
if !got_child_int {
return 8;
}
if !waited {
return 4;
}
if !ok {
return 5;
}
if pt_sig_handler(rt::os::SIGINT) != rt::os::SIG_DFL {
return 9;
}
if pt_sig_is_blocked(rt::os::SIGINT) != Some(false) {
return 11;
}
0
}

#[test]
fn sink_open_pager_releases_sigint_watcher_when_spawn_fails() {
rt::testing::check(|| {
{
let _layer_23 = rt::sys::env::Test::provide();
let _layer_24 = rt::sys::SystemFs::provide();
let _layer_25 = rt::sys::process::Test::provide();
let _layer_26 = rt::sys::signals::Test::provide();

rt::sys::env::Test::set("PATH", "/bin:/usr/bin");
let sink: OutSink = sink_open_pager(&Some(Str::lit("/bin/sh -c true")));
assert!(matches!(sink.target, OutTarget::Stdout));
assert_eq!(rt::sys::signals::Test::open_count(), 0);
assert!(!rt::sys::signals::Test::is_watching(Signal::Int));
assert!(sink_close(sink));
Ok(())
}
});
}

#[test]
fn sink_open_pager_guards_sigint_while_pager_runs_and_closes_cleanly() {
rt::testing::check(|| {
{
let _layer_27 = rt::sys::SystemFs::provide();
let _layer_28 = rt::sys::env::Test::provide();
let _layer_29 = rt::sys::SystemProcess::provide();
let _layer_30 = rt::sys::signals::Live::provide();
let _layer_31 = rt::sys::clock::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-int")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
rt::host::sys::proc_sys::_exit(pt_child_survives_sigint(&root));
}
let got_ready: bool = pt_wait_file(&rt::text(&[&root, &"/ready"]), 5000);
let killed_ok: bool = got_ready && rt::host::sys::proc_sys::kill(pid, rt::os::SIGINT) == 0;
rt::sys::clock::sleep(rt::Duration { ns: 50 * 1_000_000 });
let _ = rt::sys::write_text(&rt::text(&[&root, &"/go"]), "1").unwrap_or_else(|_| ());
if !got_ready && !matches!(rt::sys::peek_child_exit(pid), Ok(Some(_))) {
let _ = rt::host::sys::proc_sys::kill(pid, rt::sys::SIGKILL);
}
let status: i32 = rt::test::wait_status(pid)?;
assert!(got_ready);
assert!(killed_ok);
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

#[test]
fn exec_raw_words_propagates_non_zero_pager_exit_and_keeps_0_on_brokenpipe_early_quit() {
rt::testing::check(|| {
{
let _layer_32 = rt::sys::SystemFs::provide();
let _layer_33 = rt::sys::env::Test::provide();
let _layer_34 = rt::sys::SystemProcess::provide();
let _layer_35 = rt::sys::signals::Live::provide();
let _layer_36 = rt::sys::stdio::Capture::provide();
let _layer_37 = rt::sys::tty::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-rc")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let input: Str = rt::text(&[&root, &"/in.txt"]);
rt::sys::write_text(&input, "hello\n")?;
let fail_pager: Str = rt::text(&[&root, &"/fail.sh"]);
rt::sys::write_text(&fail_pager, "PATH=/usr/bin:/bin cat >/dev/null\nexit 7\n")?;
let rc_fail: u8 = exec_raw_words(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &fail_pager]), Str::lit("--decorations"), Str::lit("never"), Str::lit("--color"), Str::lit("never"), input]));
assert_eq!(rc_fail, 1);
let big: Str = rt::text(&[&root, &"/big.txt"]);
let payload: Bytes = vec![0; 2_097_152];
rt::sys::fs::write_atomic(&big, &payload)?;
let quit_pager: Str = rt::text(&[&root, &"/quit.sh"]);
rt::sys::write_text(&quit_pager, "exit 0\n")?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
let sigpipe: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let rc: u8 = exec_raw_words(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &quit_pager]), Str::lit("--decorations"), Str::lit("never"), Str::lit("--color"), Str::lit("never"), big]));
match sigpipe {
Some(g) => g.restore(),
None => {},
}
rt::host::sys::proc_sys::_exit(rc as i32);
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

pub struct FailingSignals;
impl FailingSignals {
pub fn provide() -> rt::service::Provided {
rt::sys::SIGNALS.provide_fixed(&(&Self as &dyn rt::sys::Signals))
}
}
impl rt::sys::Signals for FailingSignals {
fn open(&self, signals: &Vec<Signal>) -> Result<SignalWatcher, IoError> {
let _ = signals;
Err(rt::sys::io(IoKind::Denied, "signals"))
}
/// Non-owning tracked borrow of the watcher's pollable descriptor (tied to `w` via
/// `from { w }`), or `None` when the watcher owns no kernel descriptor (a tape's watcher).
fn poll_fd(&self, w: &SignalWatcher) -> Option<BorrowedFd> {
rt::sys::signals::poll_fd(w)
}
/// One signal that already arrived, or `None` when none is pending. Never blocks.
fn try_recv(&self, w: &SignalWatcher) -> Result<Option<Signal>, IoError> {
rt::sys::signals::try_recv(w)
}
/// Suspends until one watched signal arrives or `timeout_ns` passes (`None` waits until one
/// does), and answers it, or `None` when the timeout passed or a signal ended the wait early.
fn wait(&self, w: &SignalWatcher, timeout_ns: Option<u64>) -> Result<Option<Signal>, IoError> {
rt::sys::signals::wait(w, timeout_ns)
}
/// Spends the handle: closes the kernel descriptor and restores dispositions/masks on the
/// process-wide `1 -> 0` watcher refcount transition (on Linux, earlier closes defer their
/// per-thread unblock until the next `Signals.open`, `Signals.close`, or
/// [[std.sys.WatchedSpawn.hold]] on that thread once the count reaches zero). A watcher from
/// another layer fails `Invalid`.
fn close(&self, w: SignalWatcher) -> Result<(), IoError> {
rt::sys::signals::close(w)
}
}

#[test]
fn sink_open_pager_falls_back_to_stdout_when_sigint_guard_cannot_be_opened() {
rt::testing::check(|| {
{
let _layer_39 = rt::sys::env::Test::provide();
let _layer_40 = rt::sys::SystemFs::provide();
let _layer_41 = rt::sys::SystemProcess::provide();
let _layer_42 = rt::sys::signals::Test::provide();

{
let _layer_38 = FailingSignals::provide();

rt::sys::env::Test::set("PATH", "/bin:/usr/bin");
let sink: OutSink = sink_open_pager(&Some(Str::lit("/bin/sh -c true")));
assert!(matches!(sink.target, OutTarget::Stdout));
assert!(sink_close(sink));
Ok(())
}
}
});
}

pub(crate) fn pt_child_wait_readable(root: &str) -> i32 {
let reg_path: Str = rt::text(&[&root, &"/reg.txt"]);
let exit_script: Str = rt::text(&[&root, &"/exit0.sh"]);
let cat_script: Str = rt::text(&[&root, &"/cat.sh"]);
let fifo_path: Str = rt::text(&[&root, &"/probe.fifo"]);
let ok_w: bool = match 'try_43: {
match rt::sys::write_text(&reg_path, "x") { Ok(v) => v, Err(e) => break 'try_43 Err(rt::OneOf2::A(e)) };
match rt::sys::write_text(&exit_script, "exit 0\n") { Ok(v) => v, Err(e) => break 'try_43 Err(rt::OneOf2::A(e)) };
match rt::sys::write_text(&cat_script, "PATH=/usr/bin:/bin cat >/dev/null\n") { Ok(v) => v, Err(e) => break 'try_43 Err(rt::OneOf2::A(e)) };
let mut mk: Command = rt::sys::command("/bin/sh");
mk.args.push(Str::lit("-c"));
mk.args.push(rt::text(&[&"PATH=/usr/bin:/bin mkfifo ", &rt::os::shell_quote(&fifo_path)]));
let _ = match rt::sys::process::run(&mk) { Ok(v) => v, Err(e) => break 'try_43 Err(e) };
Ok(true)
} { Ok(v) => v, Err(rt::OneOf2::A(IoError { .. }) | rt::OneOf2::B(Nonzero { .. })) => false, };
if !ok_w {
return 2;
}
// `is_tty_path_operand` must return false for `/dev/null` and never block on a writerless FIFO.
let null_os: OsPath = rt::OsPath::from_str("/dev/null");
let fifo_os: OsPath = rt::OsPath::from_str(&fifo_path);
if is_tty_path_operand(&null_os) || is_tty_path_operand(&fifo_os) {
return 6;
}
// Regular file at EOF must return Eof immediately while a pager stays alive.
let reg_ok: bool = match 'try_44: {
let rfd: Fd = match rt::sys::fs::open(&reg_path, OpenHow::Read) { Ok(v) => v, Err(e) => break 'try_44 Err(e) };
let raw_reg: i32 = rt::os::into_raw(rfd);
let end_45__: rt::Flow<_, std::convert::Infallible, _, std::convert::Infallible> = 'defer_45: {
rt::Flow::Value({
let mut buf: Bytes = Bytes::with_capacity(8);
let mut raw_tmp: Bytes = Bytes::new();
let bfd: Fd = rt::os::from_raw(raw_reg);
let rr: Result<u64, IoError> = rt::sys::fs::read_some(bfd, &mut buf);
let _ = rt::os::into_raw(bfd);
let _ = match rr { Ok(v) => v, Err(e) => break 'defer_45 rt::Flow::Fail(e) };
let mut ls: LazySink = LazySink { want_pager: true, opened: true, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &cat_script]))) };
let step: ReadStep = read_fd_step(&reg_path, false, raw_reg, &mut buf, &mut raw_tmp, &mut ls, InputWait::PollPager);
let LazySink { sink: live_sink, watch: live_watch, .. } = ls;
pager_watch_stop_opt(live_watch);
let closed: bool = sink_close(live_sink);
Ok(matches!(step, ReadStep::Eof) && closed)
})
};
rt::sys::close_quiet(rt::os::from_raw(raw_reg));
match end_45__ {
rt::Flow::Value(v) => v,
rt::Flow::Fail(e) => Err(e),
}
} { Ok(v) => v, Err(IoError { .. }) => false, };
if !reg_ok {
return 3;
}
// Idle silent pipe must return PagerExited once the pager exits.
let mut pair: PipePair = PipePair { read: -1, write: -1 };
let piped: bool = match 'try_46: {
let _ = match rt::host::test::trap_child::pipe(&mut pair) { Ok(v) => v, Err(e) => break 'try_46 Err(e) };
Ok(true)
} { Ok(v) => v, Err(Errno { .. }) => false, };
if !piped {
return 4;
}
let mut ls2: LazySink = LazySink { want_pager: true, opened: true, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &exit_script]))) };
let mut buf2: Bytes = Bytes::new();
let mut raw_tmp2: Bytes = Bytes::new();
let step2: ReadStep = read_fd_step("pipe", false, pair.read, &mut buf2, &mut raw_tmp2, &mut ls2, InputWait::PollPager);
let LazySink { sink: done_sink, watch: done_watch, .. } = ls2;
pager_watch_stop_opt(done_watch);
let stopped: bool = matches!(done_sink.target, OutTarget::Pager) && matches!(step2, ReadStep::PagerExited);
let closed: bool = sink_close(done_sink);
rt::sys::close_quiet(rt::os::from_raw(pair.read));
rt::sys::close_quiet(rt::os::from_raw(pair.write));
if stopped && closed {
0
} else {
5
}
}

#[test]
fn read_fd_step_handles_regular_file_eof_idle_pipe_on_pager_exit_and_non_blocking_tty_probe() {
rt::testing::check(|| {
{
let _layer_47 = rt::sys::env::Test::provide();
let _layer_48 = rt::sys::SystemFs::provide();
let _layer_49 = rt::sys::SystemStdio::provide();
let _layer_50 = rt::sys::SystemProcess::provide();
let _layer_51 = rt::sys::signals::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-wait")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
rt::host::sys::proc_sys::_exit(pt_child_wait_readable(&root));
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
Ok(())
}
});
}

pub(crate) fn pt_probe_emits(data: &[u8], opts: RenderOpts, ranges: &[LineRange], changes: &[ChangeKind]) -> Result<bool, SinkErr> {
let (res, probe_stdout_empty, direct_ok, closed_ok, bytes_match) = {
let _layer_52 = rt::sys::stdio::Capture::provide();
let _layer_53 = rt::sys::process::Test::provide();
let _layer_54 = rt::sys::signals::Test::provide();

let mut out: Bytes = Bytes::new();
let sgr: ThemeSgr = if opts.color_enabled {
bake_theme_sgr(opts.palette, opts.color_depth)
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let mut scratch: Bytes = if opts.color_enabled || opts.deco_enabled {
vec![0; SCRATCH_CAP as usize]
} else {
Bytes::new()
};
let mut spans: Vec<TokenSpan> = Vec::new();
let mut probe: OutSink = sink_probe();
let res: Result<bool, SinkErr> = render_bytes(data, "t.txt", opts, &sgr, ranges, &[], changes, &mut out, &mut scratch, &mut spans, &mut probe);
let buf: Bytes = sink_into_probe(probe);
match res {
Ok(_) => {
let empty_before: bool = rt::sys::stdio::Capture::stdout_bytes().is_empty();
let mut out2: Bytes = Bytes::new();
let sgr2: ThemeSgr = if opts.color_enabled {
bake_theme_sgr(opts.palette, opts.color_depth)
} else {
ThemeSgr { bytes: [0u8; 672], off: [0u16; 21], len: [0u8; 21], hl_bytes: [0u8; 1024], hl_off: [0u16; 21], hl_len: [0u8; 21], color_id: [0u8; 21], has_underline: [false; 21], underline_mask: 0, ln_bytes: [0u8; 32], ln_len: 0, gut_bytes: [0u8; 32], gut_len: 0 }
};
let mut scratch2: Bytes = if opts.color_enabled || opts.deco_enabled {
vec![0; SCRATCH_CAP as usize]
} else {
Bytes::new()
};
let mut spans2: Vec<TokenSpan> = Vec::new();
let mut direct: OutSink = sink_stdout();
let res2: Result<bool, SinkErr> = render_bytes(data, "t.txt", opts, &sgr2, ranges, &[], changes, &mut out2, &mut scratch2, &mut spans2, &mut direct);
let closed: bool = sink_close(direct);
let expected: Vec<u8> = rt::sys::stdio::Capture::stdout_bytes();
let same: bool = &buf == &expected;
(Ok(!buf.is_empty()), empty_before, matches!(res2, Ok(_)), closed, same)
},
Err(e) => (Err(e), true, true, true, true),
}
};
assert!(probe_stdout_empty);
assert!(direct_ok);
assert!(closed_ok);
assert!(bytes_match);
res
}

#[test]
fn sink_probe_matches_exact_emitted_output_for_diff_ranges_squeeze_limit_0_and_overflow() {
rt::testing::check(|| {
let data: &[u8] = b"1\n2\n3\n4\n5\n6\n7\n8\n9\n";
// ChangeKind table is 1-based (index 0 unused); lines 2 and 8 are modified.
let changes: Vec<ChangeKind> = vec![ChangeKind::None, ChangeKind::None, ChangeKind::Modified, ChangeKind::None, ChangeKind::None, ChangeKind::None, ChangeKind::None, ChangeKind::None, ChangeKind::Modified, ChangeKind::None];
let mut opts: RenderOpts = bt_opts(style_plain(), false, false, 80);
opts.diff_only = true;
opts.diff_context = 0;
let gap: Vec<LineRange> = vec![LineRange { start: 5, end: 5 }];
let hit: Vec<LineRange> = vec![LineRange { start: 8, end: 8 }];
assert!(matches!(pt_probe_emits(data, opts, &gap, &changes), Ok(false)));
assert!(matches!(pt_probe_emits(data, opts, &hit, &changes), Ok(true)));
assert!(matches!(pt_probe_emits(data, opts, &[], &[]), Ok(false)));
opts.diff_only = false;
let past: Vec<LineRange> = vec![LineRange { start: 20, end: 30 }];
assert!(matches!(pt_probe_emits(data, opts, &past, &[]), Ok(false)));
opts.color_enabled = true;
assert!(matches!(pt_probe_emits(b"\x00", opts, &past, &[]), Ok(true)));
let mut num_style = style_plain();
num_style.numbers = true;
let num_opts: RenderOpts = bt_opts(num_style, false, true, 80);
assert!(matches!(pt_probe_emits(b"", num_opts, &[], &[]), Ok(false)));
assert!(matches!(pt_probe_emits(b"one\n", num_opts, &past, &[]), Ok(false)));
assert!(matches!(pt_probe_emits(b"\x00", num_opts, &past, &[]), Ok(true)));
// Non-empty all-blank input with `-s --squeeze-limit=0` emits 0 bytes.
let mut sq_opts: RenderOpts = bt_opts(style_plain(), false, false, 80);
sq_opts.squeeze_blank = true;
sq_opts.squeeze_limit = 0;
assert!(matches!(pt_probe_emits(b"\n\n\n\r\n", sq_opts, &[], &[]), Ok(false)));
assert!(matches!(pt_probe_emits(b"\nx\n", sq_opts, &[], &[]), Ok(true)));
// Empty input with `--style=header-filesize` and unknown size emits 0 bytes.
let mut sz_style = style_plain();
sz_style.header_filesize = true;
let sz_opts: RenderOpts = bt_opts(sz_style, false, true, 80);
assert!(matches!(pt_probe_emits(b"", sz_opts, &[], &[]), Ok(false)));
let plain_opts: RenderOpts = bt_opts(style_plain(), false, false, 80);
// IO_BUF_CAP is the exact probe limit; one byte more triggers ProbeOverflow.
let mut exact: Bytes = Bytes::with_capacity(IO_BUF_CAP as usize);
for _i in 0..IO_BUF_CAP {
rt::push_byte(&mut exact, b'a');
}
assert!(matches!(pt_probe_emits(&exact, plain_opts, &[], &[]), Ok(true)));
let mut over_one: Bytes = Bytes::with_capacity((IO_BUF_CAP + 1) as usize);
for _i in 0..(IO_BUF_CAP + 1) {
rt::push_byte(&mut over_one, b'a');
}
assert!(matches!(pt_probe_emits(&over_one, plain_opts, &[], &[]), Err(SinkErr::ProbeOverflow)));
// Output past IO_BUF_CAP triggers ProbeOverflow rather than buffering unboundedly.
let mut big: Bytes = Bytes::with_capacity((IO_BUF_CAP + 1024) as usize);
for _i in 0..(IO_BUF_CAP + 1024) {
rt::push_byte(&mut big, b'a');
}
assert!(matches!(pt_probe_emits(&big, plain_opts, &[], &[]), Err(SinkErr::ProbeOverflow)));
Ok(())
});
}

#[test]
fn should_page_inputs_disables_paging_for_tty_stdin_and_stdin_alias_paths() {
rt::testing::check(|| {
{
let _layer_59 = rt::sys::env::Test::provide();

let env: TermEnv = TermEnv { stdout_tty: true, width: 80, color_depth: ColorDepth::C256 };
let cfg_stdin: Config = bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("-")])?;
assert!(should_page(&cfg_stdin, env));
assert!(!should_page_inputs(&cfg_stdin, env, true));
assert!(should_page_inputs(&cfg_stdin, env, false));
let cfg_mixed: Config = bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("a.txt"), Str::lit("-")])?;
assert!(!should_page_inputs(&cfg_mixed, env, true));
assert!(should_page_inputs(&cfg_mixed, env, false));
assert!(parse_fd_alias_path("//dev/fd/5") == Some(5));
assert!(parse_fd_alias_path("/dev/./fd/5") == Some(5));
assert!(parse_fd_alias_path("/dev/fd/5") == Some(5));
assert!(parse_fd_alias_path("/dev/stdin") == Some(0));
assert!(parse_fd_alias_path("/dev/stdout") == Some(1));
assert!(parse_fd_alias_path("/dev/stderr") == Some(2));
assert!(parse_fd_alias_path("/dev/fd/0") == Some(0));
assert!(parse_fd_alias_path("/dev/fd/2147483647") == Some(2147483647));
assert!(parse_fd_alias_path("/proc/self/fd/12") == Some(12));
assert!(parse_fd_alias_path("/proc/thread-self/fd/0") == Some(0));
assert!(parse_fd_alias_path("dev/fd/0") == None);
assert!(parse_fd_alias_path("/dev/fd/") == None);
assert!(parse_fd_alias_path("/dev/fd/+0") == None);
assert!(parse_fd_alias_path("/dev/fd/-1") == None);
assert!(parse_fd_alias_path("/dev/fd/abc") == None);
assert!(parse_fd_alias_path("/dev/fd/2147483648") == None);
assert!(parse_fd_alias_path("/dev/fd/0/extra") == None);
assert!(parse_fd_alias_path("/dev/fd/..") == None);
assert!(parse_fd_alias_path("/dev/stdin/") == None);
assert!(parse_fd_alias_path("/dev/stdout/") == None);
assert!(parse_fd_alias_path("/dev/stderr/") == None);
assert!(parse_fd_alias_path("/dev/fd/0/") == None);
assert!(parse_fd_alias_path("/dev/fd/5/") == None);
assert!(parse_fd_alias_path("/dev/stdin/.") == None);
assert!(parse_fd_alias_path("/dev/fd/5/.") == None);
assert!(parse_fd_alias_path("/proc/self/fd/12/") == None);
assert!(parse_fd_alias_path("/proc/self/fd/0/.") == None);
for &alias in ["/dev/stdin", "/dev/fd/0", "/proc/self/fd/0", "/proc/thread-self/fd/0"].iter() {
let cfg_alias: Config = bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("a.txt"), rt::owned(&alias)])?;
assert!(!should_page_inputs(&cfg_alias, env, true));
assert!(should_page_inputs(&cfg_alias, env, false));
}
let cfg_file: Config = bt_parse_cfg(&vec![Str::lit("--paging=always"), Str::lit("a.txt")])?;
assert!(should_page_inputs(&cfg_file, env, true));
Ok(())
}
});
}

#[test]
fn exec_raw_words_skips_pager_on_all_blank_s_squeeze_limit_0_input() {
rt::testing::check(|| {
{
let _layer_60 = rt::sys::SystemFs::provide();
let _layer_61 = rt::sys::env::Test::provide();
let _layer_62 = rt::sys::SystemProcess::provide();
let _layer_63 = rt::sys::signals::Live::provide();
let _layer_64 = rt::sys::stdio::Capture::provide();
let _layer_65 = rt::sys::tty::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-sq0")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let blanks: Str = rt::text(&[&root, &"/blanks.txt"]);
rt::sys::write_text(&blanks, "\n\n\n")?;
let rc: u8 = exec_raw_words(&raw_words(&vec![Str::lit("-s"), Str::lit("--squeeze-limit=0"), Str::lit("--decorations=never"), Str::lit("--color=never"), Str::lit("--paging=always"), Str::lit("--pager"), Str::lit("/usr/bin/false"), blanks]));
assert_eq!(rc, 0);
Ok(())
}
});
}

#[test]
fn exec_raw_words_propagates_non_zero_pager_exit_on_brokenpipe_without_spurious_stderr() {
rt::testing::check(|| {
{
let _layer_66 = rt::sys::SystemFs::provide();
let _layer_67 = rt::sys::env::Test::provide();
let _layer_68 = rt::sys::SystemProcess::provide();
let _layer_69 = rt::sys::signals::Live::provide();
let _layer_70 = rt::sys::stdio::Capture::provide();
let _layer_71 = rt::sys::tty::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-epipe-rc")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let big: Str = rt::text(&[&root, &"/big.txt"]);
let payload: Bytes = vec![0; 2_097_152];
rt::sys::fs::write_atomic(&big, &payload)?;
let fail_early: Str = rt::text(&[&root, &"/fail7.sh"]);
rt::sys::write_text(&fail_early, "exit 7\n")?;
let err_out: Str = rt::text(&[&root, &"/stderr.txt"]);
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
let sigpipe: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
rt::sys::stdio::Capture::clear_stderr();
let rc: u8 = exec_raw_words(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &fail_early]), Str::lit("--decorations"), Str::lit("never"), Str::lit("--color"), Str::lit("never"), big]));
let err_txt: Str = rt::sys::stdio::Capture::stderr_text().unwrap_or_else(|_| Str::lit("decode-err"));
let _ = rt::sys::write_text(&err_out, &err_txt).unwrap_or_else(|_| ());
match sigpipe {
Some(g) => g.restore(),
None => {},
}
rt::host::sys::proc_sys::_exit(rc as i32);
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 1);
assert_eq!(&*rt::sys::fs::read_text(&err_out)?, "");
Ok(())
}
});
}

#[test]
fn sink_close_handles_sigpipe_and_inherited_sigchld_sig_ign_and_pollpager_restores_sigchld_mask() {
rt::testing::check(|| {
{
let _layer_72 = rt::sys::SystemFs::provide();
let _layer_73 = rt::sys::env::Test::provide();
let _layer_74 = rt::sys::SystemProcess::provide();
let _layer_75 = rt::sys::signals::Live::provide();
let _layer_76 = rt::sys::stdio::Capture::provide();
let _layer_77 = rt::sys::tty::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-sig")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let kill_pipe: Str = rt::text(&[&root, &"/sigpipe.sh"]);
rt::sys::write_text(&kill_pipe, r"kill -PIPE $$; exit 7")?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let sp_pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if sp_pid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
let _ = rt::host::sys::proc_sys::signal(rt::sys::SIGPIPE, rt::os::SIG_DFL);
let sig_sink: OutSink = sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &kill_pipe])));
let is_pager: bool = matches!(sig_sink.target, OutTarget::Pager);
let closed: bool = sink_close(sig_sink);
let ok: bool = is_pager && closed;
rt::host::sys::proc_sys::_exit(if ok {
0
} else {
1
});
}
let sp_status: i32 = rt::test::wait_status(sp_pid)?;
assert_eq!((sp_status & 127), 0);
assert_eq!(((sp_status >> 8) & 255), 0);
let first: Str = rt::text(&[&root, &"/first.txt"]);
let fifo: Str = rt::text(&[&root, &"/never.fifo"]);
let sleeper: Str = rt::text(&[&root, &"/sleep.sh"]);
let quick_ok: Str = rt::text(&[&root, &"/ok.sh"]);
let ran_marker: Str = rt::text(&[&root, &"/ok.ran"]);
rt::sys::write_text(&first, "one\n")?;
rt::sys::write_text(&sleeper, "PATH=/usr/bin:/bin sleep 0.08\n")?;
rt::sys::write_text(&quick_ok, &rt::text(&[&"printf ran > ", &rt::os::shell_quote(&ran_marker), &"\nexit 0\n"]))?;
let mut mk: Command = rt::sys::command("/bin/sh");
mk.args.push(Str::lit("-c"));
mk.args.push(rt::text(&[&"PATH=/usr/bin:/bin mkfifo ", &rt::os::shell_quote(&fifo)]));
let _ = rt::sys::process::run(&mk)?;
// 1. Writerless FIFO with SIGCHLD initially blocked: wakes on pager exit and restores both
// SIGCHLD mask and SIG_DFL handler (plus SIGINT unblocked).
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGCHLD, rt::os::SIG_DFL);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGINT, rt::os::SIG_DFL);
let mut int_set: SigSet = SigSet { words: [0u64; 16] };
int_set.words[0] = 1u64 << (rt::os::SIGINT - 1) as u64;
let mut chld_set: SigSet = SigSet { words: [0u64; 16] };
chld_set.words[0] = 1u64 << (rt::os::SIGCHLD - 1) as u64;
let mut old: SigSet = SigSet { words: [0u64; 16] };
if rt::host::sys::proc_sys::sigmask(rt::os::SIG_UNBLOCK, &mut int_set, &mut old) != 0 {
rt::host::sys::proc_sys::_exit(10);
}
if rt::host::sys::proc_sys::sigmask(rt::sys::SIG_BLOCK, &mut chld_set, &mut old) != 0 {
rt::host::sys::proc_sys::_exit(11);
}
let rc: u8 = exec_raw_words_in(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &sleeper]), Str::lit("-p"), Str::lit("--color"), Str::lit("never"), first.clone(), fifo]), InputWait::PollPager);
if rc != 0 {
rt::host::sys::proc_sys::_exit(rc as i32);
}
if pt_sig_is_blocked(rt::os::SIGCHLD) != Some(true) {
rt::host::sys::proc_sys::_exit(12);
}
if pt_sig_handler(rt::os::SIGCHLD) != rt::os::SIG_DFL {
rt::host::sys::proc_sys::_exit(13);
}
if pt_sig_is_blocked(rt::os::SIGINT) != Some(false) {
rt::host::sys::proc_sys::_exit(14);
}
if pt_sig_handler(rt::os::SIGINT) != rt::os::SIG_DFL {
rt::host::sys::proc_sys::_exit(15);
}
rt::host::sys::proc_sys::_exit(0);
}
let status: i32 = rt::test::wait_status(pid)?;
assert_eq!((status & 127), 0);
assert_eq!(((status >> 8) & 255), 0);
// 2. Inherited SIGCHLD = SIG_IGN on both Linux and macOS: pager exit 0 must not auto-reap
// into ECHILD / exit 1, and SIG_IGN must be restored on exit.
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let ign_pid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if ign_pid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
let _ = rt::host::sys::proc_sys::signal(rt::os::SIGCHLD, rt::os::SIG_IGN);
let sp: Option<SigpipeGuard> = rt::sys::ignore_sigpipe_scoped().ok();
let rc: u8 = exec_raw_words_in(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &quick_ok]), Str::lit("-p"), Str::lit("--color"), Str::lit("never"), first]), InputWait::PollPager);
match sp {
Some(g) => g.restore(),
None => {},
}
if rc != 0 {
rt::host::sys::proc_sys::_exit(20 + rc as i32);
}
if pt_sig_handler(rt::os::SIGCHLD) != rt::os::SIG_IGN {
rt::host::sys::proc_sys::_exit(25);
}
rt::host::sys::proc_sys::_exit(0);
}
let ign_status: i32 = rt::test::wait_status(ign_pid)?;
assert_eq!((ign_status & 127), 0);
assert_eq!(((ign_status >> 8) & 255), 0);
assert_eq!(&*rt::sys::fs::read_text(&ran_marker)?, "ran");
Ok(())
}
});
}

#[test]
fn exec_raw_words_in_pollpager_reads_a_delayed_second_operand_fifo_without_dropping_it() {
rt::testing::check(|| {
{
let _layer_79 = rt::sys::SystemFs::provide();
let _layer_80 = rt::sys::env::Test::provide();
let _layer_81 = rt::sys::SystemProcess::provide();
let _layer_82 = rt::sys::signals::Live::provide();
let _layer_83 = rt::sys::stdio::Capture::provide();
let _layer_84 = rt::sys::tty::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-fifo")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let first: Str = rt::text(&[&root, &"/first.txt"]);
let fifo: Str = rt::text(&[&root, &"/delayed.fifo"]);
let out_file: Str = rt::text(&[&root, &"/out.txt"]);
let pager: Str = rt::text(&[&root, &"/pager.sh"]);
let writer: Str = rt::text(&[&root, &"/writer.sh"]);
rt::sys::write_text(&first, "one\n")?;
let mut mk: Command = rt::sys::command("/bin/sh");
mk.args.push(Str::lit("-c"));
mk.args.push(rt::text(&[&"PATH=/usr/bin:/bin mkfifo ", &rt::os::shell_quote(&fifo)]));
let _ = rt::sys::process::run(&mk)?;
rt::sys::write_text(&pager, &rt::text(&[&"PATH=/usr/bin:/bin cat > ", &rt::os::shell_quote(&out_file), &"\n"]))?;
rt::sys::write_text(&writer, &rt::text(&[&"PATH=/usr/bin:/bin sleep 0.15; printf 'two\\n' > ", &rt::os::shell_quote(&fifo), &"\n"]))?;
let mut wcmd: Command = rt::sys::command("/bin/sh");
wcmd.args.push(writer);
wcmd.stdout = Stream::Null;
wcmd.stderr = Stream::Null;
wcmd.timeout_ns = 3_000_000_000;
let wchild: PipeChild = rt::sys::spawn_stdin(&wcmd)?;
let status: i32 = match 'try_78: {
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let pid: i32 = match unsafe { rt::host::test::trap_child::fork() } { Ok(v) => v, Err(e) => break 'try_78 Err(e) };
if pid == 0 {
let _ = rt::host::test::trap_child::alarm(10);
let rc: u8 = exec_raw_words_in(&raw_words(&vec![Str::lit("--paging"), Str::lit("always"), Str::lit("--pager"), rt::text(&[&"/bin/sh ", &pager]), Str::lit("-p"), Str::lit("--color"), Str::lit("never"), first, fifo]), InputWait::PollPager);
rt::host::sys::proc_sys::_exit(rc as i32);
}
Ok(match rt::test::wait_status(pid) { Ok(v) => v, Err(e) => break 'try_78 Err(e) })
} { Ok(v) => v, Err(Errno { code }) => {
wchild.abort();
return Err(Errno { code }.into());
}, };
if (status & 127) != 0 || ((status >> 8) & 255) != 0 {
wchild.abort();
panic!("the reader failed");
}
let _ = wchild.close_exit().unwrap_or(Exit::Unknown);
assert_eq!(&*rt::sys::fs::read_text(&out_file)?, "one\ntwo\n");
Ok(())
}
});
}

#[test]
fn read_fd_step_retries_eagain_on_a_nonblocking_pipe_with_delayed_chunks() {
rt::testing::check(|| {
{
let _layer_86 = rt::sys::env::Test::provide();
let _layer_87 = rt::sys::SystemFs::provide();
let _layer_88 = rt::sys::SystemStdio::provide();
let _layer_89 = rt::sys::SystemProcess::provide();
let _layer_90 = rt::sys::signals::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-nbpipe")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let cat_script: Str = rt::text(&[&root, &"/cat.sh"]);
rt::sys::write_text(&cat_script, "PATH=/usr/bin:/bin cat >/dev/null\n")?;
let mut pair: PipePair = PipePair { read: -1, write: -1 };
let _ = rt::host::test::trap_child::pipe(&mut pair)?;
rt::os::fcntl_nonblocking(pair.read, true)?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let wpid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if wpid == 0 {
close_raw_fd(pair.read);
let _ = write_all_pipe(pair.write, b"first-");
watch_sleep_ms(80);
let _ = write_all_pipe(pair.write, b"second");
close_raw_fd(pair.write);
rt::host::sys::proc_sys::_exit(0);
}
close_raw_fd(pair.write);
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let rpid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if rpid == 0 {
let _ = rt::host::test::trap_child::alarm(5);
let mut ls: LazySink = LazySink { want_pager: true, opened: true, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &cat_script]))) };
let mut acc: Bytes = Bytes::new();
let mut raw_tmp: Bytes = Bytes::new();
let ok: bool = loop {
match read_fd_step("nbpipe", false, pair.read, &mut acc, &mut raw_tmp, &mut ls, InputWait::PollPager) {
ReadStep::Bytes => {},
ReadStep::Eof => break true,
ReadStep::PagerExited | ReadStep::Failed => break false,
}
};
let LazySink { sink, watch, .. } = ls;
pager_watch_stop_opt(watch);
let closed: bool = sink_close(sink);
close_raw_fd(pair.read);
let text: Str = bytes_to_str(&acc).ok().unwrap_or_default();
rt::host::sys::proc_sys::_exit(if ok && closed && text == "first-second" {
0
} else {
1
});
}
close_raw_fd(pair.read);
let wst: i32 = rt::test::wait_status(wpid)?;
let rst: i32 = rt::test::wait_status(rpid)?;
assert!((wst & 127) == 0 && ((wst >> 8) & 255) == 0);
assert!((rst & 127) == 0 && ((rst >> 8) & 255) == 0);
Ok(())
}
});
}

#[test]
fn read_fd_step_rejects_pre_pager_fallthrough_and_retries_nonblocking_pollpager_without_opening_pager() {
rt::testing::check(|| {
{
let _layer_91 = rt::sys::env::Test::provide();
let _layer_92 = rt::sys::SystemFs::provide();
let _layer_93 = rt::sys::stdio::Capture::provide();
let _layer_94 = rt::sys::SystemProcess::provide();
let _layer_95 = rt::sys::signals::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let mut pair: PipePair = PipePair { read: -1, write: -1 };
let _ = rt::host::test::trap_child::pipe(&mut pair)?;
rt::os::fcntl_nonblocking(pair.read, true)?;
let mut buf1: Bytes = Bytes::new();
let mut raw_tmp1: Bytes = Bytes::new();
let mut ls1: LazySink = LazySink { want_pager: false, opened: false, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_stdout() };
let step1: ReadStep = read_fd_step("prepager-noguard", false, pair.read, &mut buf1, &mut raw_tmp1, &mut ls1, InputWait::PollPager);
let LazySink { sink: sink1, watch: watch1, .. } = ls1;
pager_watch_stop_opt(watch1);
let closed1: bool = sink_close(sink1);
let mut buf2: Bytes = Bytes::new();
let mut raw_tmp2: Bytes = Bytes::new();
let mut ls2: LazySink = LazySink { want_pager: true, opened: false, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_stdout() };
let step2: ReadStep = read_fd_step("prepager-direct", false, pair.read, &mut buf2, &mut raw_tmp2, &mut ls2, InputWait::Direct);
let LazySink { sink: sink2, watch: watch2, .. } = ls2;
pager_watch_stop_opt(watch2);
let closed2: bool = sink_close(sink2);
close_raw_fd(pair.read);
close_raw_fd(pair.write);
let mut bpair: PipePair = PipePair { read: -1, write: -1 };
let _ = rt::host::test::trap_child::pipe(&mut bpair)?;
rt::os::fcntl_nonblocking(bpair.read, true)?;
// SAFETY: the other thread of this process, that of the harness, only waits, so it holds no lock the child needs.
let wpid: i32 = unsafe { rt::host::test::trap_child::fork() }?;
if wpid == 0 {
close_raw_fd(bpair.read);
watch_sleep_ms(50);
let _ = write_all_pipe(bpair.write, b"hi\n");
close_raw_fd(bpair.write);
rt::host::sys::proc_sys::_exit(0);
}
close_raw_fd(bpair.write);
let mut buf3: Bytes = Bytes::new();
let mut raw_tmp3: Bytes = Bytes::new();
let mut ls3: LazySink = LazySink { want_pager: true, opened: false, pager_failed: false, watch_failed: false, sigchld: SigchldGuard::None, watch: None, pager_cmd: None, sink: sink_stdout() };
let step3: ReadStep = read_fd_step("prepager-retry", false, bpair.read, &mut buf3, &mut raw_tmp3, &mut ls3, InputWait::PollPager);
let opened_after: bool = ls3.opened;
let LazySink { sink: sink3, watch: watch3, .. } = ls3;
pager_watch_stop_opt(watch3);
let closed3: bool = sink_close(sink3);
close_raw_fd(bpair.read);
let wst: i32 = rt::test::wait_status(wpid)?;
let text3: Str = bytes_to_str(&buf3).ok().unwrap_or_default();
assert!(matches!(step1, ReadStep::Failed));
assert!(matches!(step2, ReadStep::Failed));
assert!(closed1 && closed2);
assert!(matches!(step3, ReadStep::Bytes));
assert_eq!(&*text3, "hi\n");
assert!(!opened_after);
assert!(closed3);
assert!((wst & 127) == 0 && ((wst >> 8) & 255) == 0);
Ok(())
}
});
}

#[test]
fn outsink_needs_abort_keeps_child_parked_until_sink_close_aborts_it() {
rt::testing::check(|| {
{
let _layer_96 = rt::sys::env::Test::provide();
let _layer_97 = rt::sys::SystemFs::provide();
let _layer_98 = rt::sys::stdio::Capture::provide();
let _layer_99 = rt::sys::SystemProcess::provide();
let _layer_100 = rt::sys::signals::Live::provide();

rt::sys::env::Test::set("PATH", "/usr/bin:/bin");
let td: TempDir = rt::TempDir::with_prefix("bbat-pager-abort")?;
let mut td_scope = Scoped::new(td, rt::TempDir::close_quiet);
let td = &mut *td_scope;
let root: Str = rt::TempDir::path(td);
if rt::text::split_whitespace(&root).len() != 1 {
return Ok(());
}
let hold_script: Str = rt::text(&[&root, &"/hold.sh"]);
rt::sys::write_text(&hold_script, "PATH=/usr/bin:/bin; exec sleep 10 >/dev/null 2>&1\n")?;
let mut sink: OutSink = sink_open_pager(&Some(rt::text(&[&"/bin/sh ", &hold_script])));
assert!(matches!(sink.target, OutTarget::Pager));
let pid: i32 = sink_pager_pid(&sink).unwrap_or(0);
assert!(pid > 0);
sink.needs_abort = true;
let wr: Result<(), SinkErr> = sink_write(&mut sink, b"x");
assert!(matches!(wr, Err(SinkErr::Io)));
// Child remains parked and unreaped (not aborted inside sink_write).
assert!(matches!(sink.pager, Some(_)));
assert!(!sink_pid_exited(pid));
assert!(!sink_close(sink));
Ok(())
}
});
}

#[test]
fn open_cloexec_pipe_lifts_descriptors_above_stdio_and_watch_err_signaled_observes_failure_marker() {
rt::testing::check(|| {
{
let Some(p) = open_cloexec_pipe() else {
assert!(false);
return Ok(());
};
assert!(p.read >= 3 && p.write >= 3);
assert!(!fd_is_nonblocking(p.read));
rt::os::fcntl_nonblocking(p.read, true)?;
assert!(fd_is_nonblocking(p.read));
rt::os::fcntl_nonblocking(p.write, true)?;
assert!(!watch_err_signaled(p.read));
watch_signal_failed(p.write);
assert!(watch_err_signaled(p.read));
close_raw_fd(p.read);
close_raw_fd(p.write);
Ok(())
}
});
}

pub struct OverrideFdStatFs {
dev_a: u64,
lo_a: u64,
hi_a: u64,
dev_b: u64,
lo_b: u64,
hi_b: u64,
}
impl OverrideFdStatFs {
pub fn provide(dev_a: u64, lo_a: u64, hi_a: u64, dev_b: u64, lo_b: u64, hi_b: u64) -> rt::service::Provided {
let layer = std::sync::Arc::new(Self { dev_a, lo_a, hi_a, dev_b, lo_b, hi_b });
rt::sys::FS.provide(layer)
}
}
impl rt::sys::Fs for OverrideFdStatFs {
fn read(&self, path: &str) -> Result<Vec<u8>, IoError> {
rt::sys::fs::read(path)
}
/// Appends the whole file at `path` to `into`, so a caller reading many files reuses one
/// buffer. A failure leaves the bytes and length of `into` as they were; its capacity may
/// have grown.
fn read_into(&self, path: &str, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into(path, into)
}
fn read_text(&self, path: &str) -> Result<Str, rt::OneOf2<IoError, Malformed>> {
rt::sys::fs::read_text(path)
}
/// Replaces `path` with `bytes`. Under [[std.sys.SystemFs]], delegates to
/// [[std.os.save_atomic]]: writes a sibling temporary file, flushes file data to stable
/// storage (`fsync` or its platform equivalent), atomically renames it over `path`, and syncs
/// the parent directory. On POSIX, replacing an existing regular file preserves its `0777`
/// mode bits; creating a new file uses mode `0600` masked by `umask`.
///
/// [[std.sys.Fs.write_atomic]] also uses a sibling temporary file and atomic rename, but omits
/// `fsync`, so use it for fast atomic replacement when power-loss durability is not required.
/// [[std.sys.Fs.open]] (or [[std.sys.Fs.open_mode_os]]) with [[std.sys.Fs.write_all]] streams
/// directly without temporary files or `fsync`. Use [[std.sys.Fs.write_durable]] for explicit
/// [[std.os.SyncMode]] control.
fn write(&self, path: &str, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write(path, bytes)
}
/// What `dir` holds, without `.`, `..` or names that aren't UTF-8. [[std.sys.SystemFs]] sorts it
/// by name.
fn list(&self, dir: &str) -> Result<Vec<DirEntry>, IoError> {
rt::sys::fs::list(dir)
}
/// Lists `dir` as [[std.sys.Fs.list]] does, plus the raw bytes of any entry name that is not
/// valid UTF-8 (`invalid`). UTF-8-only virtual layers inherit empty `invalid` via `list`.
fn list_lossless(&self, dir: &str) -> Result<DirListing, IoError> {
rt::sys::fs::list_lossless(dir)
}
/// Metadata for `path` itself, the entry a symbolic link is rather than its target (`lstat`):
/// a link answers `kind = FileKind.Symlink`, so a caller tells the two apart. [[std.sys.Fs.lstat]]
/// spells the same guarantee for code where the `lstat` answer is the point.
fn stat(&self, path: &str) -> Result<Stat, IoError> {
rt::sys::fs::stat(path)
}
fn stat_fd(&self, fd: Fd) -> Result<Stat, IoError> {
let raw: i32 = fd.raw;
let (dev, inode, inode_hi) = if raw == 10 {
(self.dev_a, self.lo_a, self.hi_a)
} else {
(self.dev_b, self.lo_b, self.hi_b)
};
Ok(Stat { kind: FileKind::Other, len: 0, modified: Timestamp { ns: 0 }, inode, inode_hi, dev, mode: 0, changed: Timestamp { ns: 0 }, nlink: 0 })
}
/// Initial byte reservation hint (at most `READ_BACKED_PREALLOC_CAP`) for
/// [[std.sys.Fs.read_regular_bounded_fd]] on regular files larger than `READ_PREALLOC_CAP`.
/// Defaults to `READ_PREALLOC_CAP` (and `priv` keeps it out of the public surface and implicit
/// `..` forwarding); [[std.sys.SystemFs]] answers the block-backed `fstat` hint.
fn read_prealloc_fd(&self, _fd: Fd) -> u64 {
rt::sys::fs::read_prealloc_fd(_fd)
}
fn remove(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove(path)
}
fn rename(&self, from: &str, to: &str) -> Result<(), IoError> {
rt::sys::fs::rename(from, to)
}
/// Creates `path` atomically with permission bits `mode` (masked by umask; e.g. `0o700` = `448`
/// for private scratch directories). In-memory/simulated layers ignore POSIX mode bits.
fn create_dir_mode(&self, path: &str, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode(path, mode)
}
fn read_link(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::read_link(path)
}
/// Resolves `path` against the working directory, expanding symbolic links and folding `.`
/// and `..`. Missing trailing components stay folded after their resolved prefix; an empty
/// path or a missing component before `..` fails `NotFound`, a non-directory parent
/// (including before `..`) fails `NotDir`, and a symlink cycle fails `ELOOP`. If the path
/// or a link in its final component ends in a separator or a `.` component, resolving
/// an existing non-directory fails `NotDir`.
fn resolve(&self, path: &str) -> Result<Str, IoError> {
rt::sys::fs::resolve(path)
}
/// Whether anything stands at `path` (`lstat`, so a dangling symlink counts). A missing
/// entry, or a parent that is no directory, answers `false`; any other failure fails.
fn exists(&self, path: &str) -> Result<bool, IoError> {
rt::sys::fs::exists(path)
}
/// Makes the directory `path` and every missing one above it, like `mkdir -p`. A directory
/// or symlink already standing at a step is fine; anything else in the way fails `Exists`.
fn make_dir_all(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::make_dir_all(path)
}
/// Removes the file, link or whole directory tree at `path`, like `rm -r`, unlinking a
/// symlink and never following it. A `path` that is already gone is done, not a failure.
/// When removing an entry inside a directory fails, `IoError.path` names that entry.
fn remove_tree(&self, path: &str) -> Result<(), IoError> {
rt::sys::fs::remove_tree(path)
}
/// Opens `path` as `how` asks (permission bits `0644` when it creates the file). The
/// descriptor is close-on-exec, and `close` is the only way to give it back.
fn open(&self, path: &str, how: OpenHow) -> Result<Fd, IoError> {
rt::sys::fs::open(path, how)
}
/// Reads once from `fd` onto the end of `into` (`std.bytes.Bytes.read_from_fd`): how many
/// bytes landed, `0` at end of file.
fn read_some(&self, fd: Fd, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_some(fd, into)
}
/// Writes all of `bytes` to `fd`.
fn write_all(&self, fd: Fd, bytes: &[u8]) -> Result<(), IoError> {
rt::sys::fs::write_all(fd, bytes)
}
/// Flushes `fd`'s written bytes as `how` asks (`std.os.sync_as`).
fn sync(&self, fd: Fd, how: SyncMode) -> Result<(), IoError> {
rt::sys::fs::sync(fd, how)
}
/// Takes the advisory lock `how` names on `fd`, or releases it (`Unlock`). A whole-file lock
/// request replaces the previous whole-file mode for the same open file description; repeating
/// a held mode does not stack another lock. Conversion between shared and exclusive need not be
/// atomic: on Linux and Windows the previous lock may be released before the new mode is
/// acquired, and if acquiring the new mode then fails, the previous lock is not restored. All
/// byte-range modes (`Range*`, including `RangeTestExclusive` and `RangeUnlock`) require
/// `len > 0` and `start + len <= std.sys.MAX_FILE_LEN`; `len == 0` or a range past
/// `std.sys.MAX_FILE_LEN` fails with `IoKind.Invalid` (`EINVAL`). On Windows, byte-range modes
/// overlapping the reserved sentinel byte `0x7FFF_FFFF_0000_0000` also fail with
/// `IoKind.Invalid` (`EINVAL`). To test a whole-file lock without waiting, open the file again
/// and lock that descriptor with `.ExclusiveNonBlocking`: `IoKind.WouldBlock` means someone
/// holds it.
fn lock(&self, fd: Fd, how: FlockMode) -> Result<(), IoError> {
rt::sys::fs::lock(fd, how)
}
/// The size in bytes of the file open as `fd` (`fstat`).
fn size(&self, fd: Fd) -> Result<u64, IoError> {
rt::sys::fs::size(fd)
}
/// Appends up to `len` bytes of the file open as `fd`, from file offset `at`, to `into`
/// (`pread`, so the descriptor's own offset is neither read nor moved): how many landed,
/// fewer than `len` only at end of file. A failure leaves `into` as it was.
fn read_at(&self, fd: Fd, at: u64, len: u64, into: &mut Bytes) -> Result<u64, IoError> {
rt::sys::fs::read_at(fd, at, len, into)
}
/// Writes all of `bytes` to the file open as `fd` starting at file offset `at` (`pwrite`, so
/// the descriptor's own offset is neither read nor moved), returning `bytes.len` once all bytes
/// have landed. Rejects `at > MAX_FILE_LEN`, `at + bytes.len > MAX_FILE_LEN`, `OpenHow.Append`
/// (`Invalid` / `EINVAL`), and read-only descriptors (`io_of(EBADF)`).
fn write_at(&self, fd: Fd, at: u64, bytes: &[u8]) -> Result<u64, IoError> {
rt::sys::fs::write_at(fd, at, bytes)
}
/// Cuts or extends the file open as `fd` to exactly `len` bytes (`ftruncate`); an
/// extension reads back as zeros.
fn truncate(&self, fd: Fd, len: u64) -> Result<(), IoError> {
rt::sys::fs::truncate(fd, len)
}
/// Returns `(pid, nonce)` to seed exclusive sibling temp filenames beside `leaf` in
/// [[std.sys.Fs.write_atomic]]: real `(getpid, temp_nonce)` on host filesystems and
/// deterministic `(0, 0)` on virtual or simulated filesystems.
fn temp_seed(&self, leaf: &str) -> (i32, u64) {
rt::sys::fs::temp_seed(leaf)
}
/// Copies the regular file at `from` to `to` under `opts`, answering the bytes copied.
/// Never follows symlinks at either end, rejects self-copy/hardlinks, and publishes atomically.
fn copy_file_with(&self, from: &str, to: &str, opts: CopyOptions) -> Result<u64, IoError> {
rt::sys::fs::copy_file_with(from, to, opts)
}
/// Opaque [[std.sys.NativeFileFd]] witness carrying a non-owning borrow of `fd` when it names
/// a real OS descriptor handled by [[std.sys.SystemFs]] (`Some`), or `None` for virtual,
/// in-memory or simulated layers whose descriptors are not kernel file descriptors.
fn native_fd(&self, fd: Fd) -> Option<NativeFileFd> {
rt::sys::fs::native_fd(fd)
}
/// Whether the caller may create, write, rename and remove entries directly beneath
/// this directory and its pinned subdirectories using native descriptor-relative calls.
/// A reopened directory must match the still-open `dir` by file identity. Forwarding
/// [[std.sys.Fs.native_fd]] alone leaves these mutations under layer control.
fn allow_native_child_mutations(&self, _dir: Fd) -> bool {
rt::sys::fs::allow_native_child_mutations(_dir)
}
/// Sealed token gating the file-watcher helpers (`std.sys.pal_watch_*`), which call the system
/// directly with paths and descriptor numbers of the caller's choosing. Defaults to `None` (and
/// `priv` prevents external calls and implicit `..` forwarding), so a layer that narrows
/// `std.sys.Fs` turns them off; only [[std.sys.SystemFs]] returns `Some`.
fn native_watch_token(&self) -> Option<NativeWatchToken> {
rt::sys::fs::native_watch_token()
}
fn close(&self, fd: Fd) -> Result<(), IoError> {
rt::sys::fs::close(fd)
}
/// Opens lossless `OsPath` `path` as `how` asks with explicit POSIX permission bits `mode`
/// when creating a new file (ignored on virtual/in-memory layers).
fn open_mode_os(&self, path: &OsPath, how: OpenHow, mode: u32) -> Result<Fd, IoError> {
rt::sys::fs::open_mode_os(path, how, mode)
}
/// Appends the whole file at lossless `OsPath` `path` to `into`.
fn read_into_os(&self, path: &OsPath, into: &mut Bytes) -> Result<(), IoError> {
rt::sys::fs::read_into_os(path, into)
}
/// Durably writes `bytes` to lossless `OsPath` `path` (`save_atomic`).
fn write_os(&self, path: &OsPath, bytes: &Vec<u8>) -> Result<(), IoError> {
rt::sys::fs::write_os(path, bytes)
}
/// Metadata for lossless `OsPath` `path` itself without following a final symbolic link (`lstat`).
fn stat_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_os(path)
}
/// Metadata for lossless `OsPath` `path` following symbolic links (`stat`).
fn stat_follow_os(&self, path: &OsPath) -> Result<Stat, IoError> {
rt::sys::fs::stat_follow_os(path)
}
/// Whether anything stands at lossless `OsPath` `path` (`lstat`, so a dangling symlink counts).
fn exists_os(&self, path: &OsPath) -> Result<bool, IoError> {
rt::sys::fs::exists_os(path)
}
/// Removes the file, symlink, or empty directory at lossless `OsPath` `path`.
fn remove_os(&self, path: &OsPath) -> Result<(), IoError> {
rt::sys::fs::remove_os(path)
}
/// Atomically renames lossless `OsPath` `from` over `to`.
fn rename_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::rename_os(from, to)
}
/// Hard-links lossless `OsPath` `from` to `to`, failing `Exists` if `to` already exists.
fn link_os(&self, from: &OsPath, to: &OsPath) -> Result<(), IoError> {
rt::sys::fs::link_os(from, to)
}
/// Creates a symbolic link at `link` pointing to `target` (`symlinkat(2)` on POSIX). Fails
/// `ENOSYS` on Windows, WASM, and virtual layers unless overridden (implemented by
/// [[std.sys.MemFs]] and [[std.sys.SimFs]]).
fn symlink(&self, _target: &str, link: &str) -> Result<(), IoError> {
rt::sys::fs::symlink(_target, link)
}
/// Creates directory at lossless `OsPath` `path` with permission bits `mode`.
fn create_dir_mode_os(&self, path: &OsPath, mode: u32) -> Result<(), IoError> {
rt::sys::fs::create_dir_mode_os(path, mode)
}
/// Flushes directory metadata at lossless `OsPath` `dir` (`""` means working directory `"."`).
fn sync_dir_os(&self, dir: &OsPath) -> Result<(), IoError> {
rt::sys::fs::sync_dir_os(dir)
}
/// Maps regular file at lossless `OsPath` `path` read-only as a linear `std.ReadMap`.
fn mmap_ro_os(&self, path: &OsPath) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_os(path)
}
/// Maps the regular file already open as `fd` read-only over that descriptor, without
/// re-resolving any path (no TOCTOU): `SystemFs` maps it directly with one `fstat`, while
/// `MemFs`/`SimFs` answer an owned point-in-time snapshot of the open descriptor's bytes.
fn mmap_ro_fd(&self, fd: Fd) -> Result<ReadMap, IoError> {
rt::sys::fs::mmap_ro_fd(fd)
}
/// Maps the shared-memory regular file already open as `fd` read-only as an aliasing-safe
/// `std.SharedReadMap`: another process may write the pages concurrently, so reads go only
/// through bounds-checked atomic loads (`load_u32_le`, `load_u64_le`, `copy_out`).
fn mmap_shm_ro_fd(&self, fd: Fd) -> Result<SharedReadMap, IoError> {
rt::sys::fs::mmap_shm_ro_fd(fd)
}
/// Reads once from `fd` onto the end of `into`, appending at most `max_bytes` bytes even when
/// `into` holds more spare capacity. When `max_bytes == 0`, returns `0` immediately without
/// reserving capacity or issuing a read (pass `max_bytes > 0` to distinguish a zero cap from
/// EOF). On [[std.sys.SystemFs]], the single read requests
/// `min(max_bytes, max(spare, std.sys.READ_SPARE), std.os.IO_MAX)` bytes (never reserving an
/// unbounded `max_bytes` upfront and never consuming more than `max_bytes` from a non-seekable
/// stream), reusing existing spare capacity without allocating when it already covers the
/// request, retrying `EINTR`, and leaving `into`'s length and existing bytes unchanged on EOF
/// or error (capacity may have grown). [[std.sys.SimFs]] and [[std.sys.MemFs]] read at most
/// `min(max_bytes, std.sys.READ_SPARE)` bytes and advance the descriptor cursor by the exact
/// count returned. Layers that do not override this op fail `std.os.ENOTSUP` (even when
/// `max_bytes == 0`) rather than calling [[std.sys.Fs.read_some]] and truncating, which would
/// discard unread bytes from a non-seekable stream.
fn read_some_max(&self, _fd: Fd, _into: &mut Bytes, _max_bytes: u64) -> Result<u64, IoError> {
rt::sys::fs::read_some_max(_fd, _into, _max_bytes)
}
/// Atomically exchanges the directory entries at `from` and `to` without following a trailing
/// symbolic link on either path (`renameat2(RENAME_EXCHANGE)` on Linux,
/// `renameatx_np(RENAME_SWAP)` on macOS). Both paths must already exist on the same filesystem
/// and may differ in kind (for example a regular file and a directory, or a file and a
/// symbolic link). Exchanging an existing path with itself is a no-op; a missing path leaves
/// the other untouched and fails `NotFound`. Never simulates exchange with a non-atomic
/// multi-step rename: [[std.sys.SystemFs]] fails `std.os.ENOTSUP` on Windows, `std.os.ENOSYS`
/// on WASM, and propagates unsupported-filesystem errors unchanged. Layers that do not
/// override this op fail `std.os.ENOTSUP`.
fn exchange(&self, _from: &str, _to: &str) -> Result<(), IoError> {
rt::sys::fs::exchange(_from, _to)
}
/// Sets access and modification timestamps on `path`, following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, 0)` on POSIX; `SetFileInformationByHandle(FileBasicInfo)`
/// on Windows). Because [[std.sys.Stat]] exposes only `modified`, [[std.sys.MemFs]] and
/// [[std.sys.SimFs]] accept `atime` and store only `mtime`. Both virtual layers use a
/// deterministic counter updated only by `set_times*`, not wall-clock writes or truncates.
/// Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times(path, _atime, _mtime)
}
/// Sets access and modification timestamps on `path` without following a trailing symbolic link
/// (`utimensat(AT_FDCWD, path, times, AT_SYMLINK_NOFOLLOW)` on POSIX; `FILE_FLAG_OPEN_REPARSE_POINT`
/// on Windows), so dangling symbolic links succeed. Fails `ENOSYS` on WASM and on layers that
/// do not override this op.
fn set_times_nofollow(&self, path: &str, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_nofollow(path, _atime, _mtime)
}
/// Sets access and modification timestamps on open descriptor `fd` (`futimens(2)` on POSIX;
/// `SetFileInformationByHandle(FileBasicInfo)` with a `ReOpenFile` fallback on Windows). Works
/// on read-only and directory descriptors on POSIX, Windows, [[std.sys.MemFs]], and
/// [[std.sys.SimFs]]. Fails `ENOSYS` on WASM and on layers that do not override this op.
fn set_times_fd(&self, _fd: Fd, _atime: FileTime, _mtime: FileTime) -> Result<(), IoError> {
rt::sys::fs::set_times_fd(_fd, _atime, _mtime)
}
}

#[test]
fn fd_same_inode_compares_full_stat_file_id_and_rejects_unavailable_zero_inodes() {
rt::testing::check(|| {
{
let _layer_107 = rt::sys::MemFs::provide();

assert!(!fd_same_inode(-1, -1));
assert!(fd_same_inode(10, 10));
// Matching 128-bit identity, including dev == 0 with low-only or high-only inode.
{
let _layer_101 = OverrideFdStatFs::provide(0, 7, 0, 0, 7, 0);

assert!(fd_same_inode(10, 11));
}
{
let _layer_102 = OverrideFdStatFs::provide(0, 0, 5, 0, 0, 5);

assert!(fd_same_inode(10, 11));
}
// Distinct high word or distinct device.
{
let _layer_103 = OverrideFdStatFs::provide(3, 7, 1, 3, 7, 2);

assert!(!fd_same_inode(10, 11));
}
{
let _layer_104 = OverrideFdStatFs::provide(3, 7, 0, 4, 7, 0);

assert!(!fd_same_inode(10, 11));
}
// All-zero inode is unavailable even on a non-zero device, so two absent IDs do not match.
{
let _layer_105 = OverrideFdStatFs::provide(9, 0, 0, 9, 0, 0);

assert!(!fd_same_inode(10, 11));
}
{
let _layer_106 = OverrideFdStatFs::provide(0, 0, 0, 0, 0, 0);

assert!(!fd_same_inode(10, 11));
Ok(())
}
}
});
}
