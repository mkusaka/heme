//! `apps/bbat/io_pager_tests.blood`: starting a pager with the caller's process group and
//! streams, ending it on a broken pipe, and waiting for input while it runs.
use super::child;
use super::support::*;
use crate::app::{should_page, should_page_inputs};
use crate::input::{Reader, Wait, fd_alias, is_tty_path};
use crate::render::Selection;
use crate::sink::{Output, Probe, Sink, SinkErr, disposition, faults, pager_command};
use crate::types::*;
use crate::watch;
use rustix::fs::{OFlags, fcntl_setfl};
use std::fs::File;
use std::io::{self, PipeReader, Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PATH: &str = "/usr/bin:/bin";
const NO_COLOR: [&str; 7] = [
    "--paging",
    "always",
    "--decorations",
    "never",
    "--color",
    "never",
    "--pager",
];

fn pt_env() -> TestEnv {
    let env = TestEnv::default();
    env.set("PATH", PATH);
    env
}

/// A temporary directory whose path is one word, because pager commands split at spaces.
fn pt_tempdir() -> tempfile::TempDir {
    let td = tempdir();
    assert!(!path_of(td.path()).contains(char::is_whitespace));
    td
}

/// Write a script and return the pager command that runs it.
fn pt_script(root: &Path, name: &str, body: &str) -> String {
    let path = root.join(name);
    write_file(&path, body);
    format!("/bin/sh {}", path_of(&path))
}

fn pt_read(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join(name)).unwrap()
}

fn pt_mkfifo(root: &Path, name: &str) -> String {
    let path = path_of(&root.join(name));
    let status = Command::new("mkfifo").arg(&path).status().unwrap();
    assert!(status.success());
    path
}

/// `sink_open_pager`: start the pager at once, or keep `out`.
fn sink_open_pager<'a>(out: &'a mut dyn Write, command: &str) -> Sink<'a> {
    let mut sink = Sink::stdout(out);
    sink.want_pager(Some(command.into()), PATH.into());
    sink.ensure_pager();
    sink
}

fn pt_redirect_fd(target: i32, path: &Path) {
    let file = File::create(path).unwrap();
    // SAFETY: both descriptors are open, and only this process sees the change.
    assert_eq!(unsafe { libc::dup2(file.as_raw_fd(), target) }, target);
}

/// Shell code that writes the shell's own process group to `$root/<name>`.
fn pt_pgid_probe(root: &Path, name: &str) -> String {
    let dest = path_of(&root.join(name));
    format!("PATH=/usr/bin:/bin ps -o pgid= -p \"$$\" > '{dest}'\n")
}

pub fn pt_child_pgrp_and_stdout(root: &Path) -> i32 {
    pt_redirect_fd(1, &root.join("stdout.txt"));
    pt_redirect_fd(2, &root.join("stderr.txt"));
    write_file(&root.join("caller.sh"), pt_pgid_probe(root, "caller.pgid"));
    let caller = Command::new("/bin/sh").arg(root.join("caller.sh")).status();
    if !caller.is_ok_and(|s| s.success()) {
        return 4;
    }
    let body = pt_pgid_probe(root, "child.pgid") + "printf 'err-ok\\n' >&2\ncat\n";
    let command = pt_script(root, "pager.sh", &body);
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &command);
    if !sink.pager_running() {
        return 5;
    }
    if sink.write(b"hello pager\n").is_err() {
        return 6;
    }
    if !sink.close() {
        return 7;
    }
    0
}

pub fn pt_child_broken_pipe(root: &Path) -> i32 {
    let command = pt_script(root, "exit.sh", "exit 0\n");
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &command);
    if !sink.pager_running() {
        return 3;
    }
    let chunk = vec![0; 65_536];
    let failed = (0..64).find_map(|_| sink.write(&chunk).err());
    let closed = sink.close();
    if failed != Some(SinkErr::BrokenPipe) {
        return 4;
    }
    if !closed {
        return 5;
    }
    0
}

#[test]
fn pager_command_inherits_stdout_and_stderr_and_keeps_caller_process_group() {
    let mut cmd = pager_command(Some("sh -c true"), "/bin:/usr/bin").unwrap();
    // `Command` hides its settings, so look at the child it starts.
    let mut child = cmd.spawn().unwrap();
    assert!(child.stdin.is_some());
    assert!(child.stdout.is_none());
    assert!(child.stderr.is_none());
    let pid = child.id() as i32;
    // SAFETY: these calls only read process attributes; `pid` is an unreaped child.
    unsafe {
        assert_eq!(libc::getpgid(pid), libc::getpgrp());
        assert_eq!(libc::getsid(pid), libc::getsid(0));
    }
    assert!(child.wait().unwrap().success());
}

#[test]
fn sink_open_pager_shares_caller_process_group_and_inherits_redirected_stdio() {
    let td = pt_tempdir();
    let root = td.path();
    child::run("pgrp_and_stdout", root);
    assert_eq!(pt_read(root, "stdout.txt"), "hello pager\n");
    assert_eq!(pt_read(root, "stderr.txt"), "err-ok\n");
    let caller = pt_read(root, "caller.pgid");
    assert!(!caller.trim().is_empty());
    assert_eq!(pt_read(root, "child.pgid").trim(), caller.trim());
}

#[test]
fn sink_open_pager_maps_broken_pipe_and_closes_pager_cleanly() {
    child::run("broken_pipe", pt_tempdir().path());
}

fn pt_wait_file(path: &Path) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn pt_sig_handler(signal: i32) -> libc::sighandler_t {
    disposition(signal).unwrap().sa_sigaction
}

fn pt_signal(signal: i32, handler: libc::sighandler_t) {
    // SAFETY: `handler` is SIG_DFL or SIG_IGN.
    unsafe { libc::signal(signal, handler) };
}

/// Block or unblock `signal` in this thread.
fn pt_sigmask(how: i32, signal: i32) {
    // SAFETY: the set is an initialized local.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, signal);
        assert_eq!(libc::pthread_sigmask(how, &set, std::ptr::null_mut()), 0);
    }
}

fn pt_sig_is_blocked(signal: i32) -> bool {
    // SAFETY: a null new set only reads into the initialized local.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        assert_eq!(
            libc::pthread_sigmask(libc::SIG_BLOCK, std::ptr::null(), &mut set),
            0
        );
        libc::sigismember(&set, signal) == 1
    }
}

fn pt_kill(pid: u32, signal: i32) -> bool {
    // SAFETY: `pid` is a child that this process has not reaped.
    unsafe { libc::kill(pid as i32, signal) == 0 }
}

pub fn pt_child_survives_sigint(root: &Path) -> i32 {
    pt_signal(libc::SIGINT, libc::SIG_DFL);
    pt_sigmask(libc::SIG_UNBLOCK, libc::SIGINT);
    let quoted = |name: &str| format!("'{}'", path_of(&root.join(name)));
    let body = format!(
        "trap 'printf got > \"{}\"' INT\nprintf 1 > {}\nn=0; while [ ! -f {} ] && \
         [ \"$n\" -lt 250 ]; do PATH=/usr/bin:/bin sleep 0.02; n=$((n+1)); done\n",
        path_of(&root.join("got_int")),
        quoted("pager_ready"),
        quoted("go"),
    );
    let command = pt_script(root, "cat_sink.sh", &body);
    let mut out = io::sink();
    let sink = sink_open_pager(&mut out, &command);
    let Some(pager) = &sink.pager else {
        return 3;
    };
    if !pt_wait_file(&root.join("pager_ready")) {
        return 6;
    }
    if !pt_kill(pager.child.id(), libc::SIGINT) {
        return 7;
    }
    let got_child_int = pt_wait_file(&root.join("got_int"));
    write_file(&root.join("ready"), "1");
    let waited = pt_wait_file(&root.join("go"));
    let ok = sink.close();
    if !got_child_int {
        return 8;
    }
    if !waited {
        return 4;
    }
    if !ok {
        return 5;
    }
    if pt_sig_handler(libc::SIGINT) != libc::SIG_DFL {
        return 9;
    }
    if pt_sig_is_blocked(libc::SIGINT) {
        return 11;
    }
    0
}

pub fn pt_child_spawn_fails(_: &Path) -> i32 {
    pt_signal(libc::SIGINT, libc::SIG_DFL);
    faults::SPAWN.set(true);
    let mut out = io::sink();
    let sink = sink_open_pager(&mut out, "/bin/sh -c true");
    if sink.pager_running() {
        return 2;
    }
    if pt_sig_handler(libc::SIGINT) != libc::SIG_DFL {
        return 3;
    }
    i32::from(!sink.close())
}

#[test]
fn sink_open_pager_releases_sigint_watcher_when_spawn_fails() {
    child::run("spawn_fails", pt_tempdir().path());
}

#[test]
fn sink_open_pager_guards_sigint_while_pager_runs_and_closes_cleanly() {
    let td = pt_tempdir();
    let root = td.path();
    let mut child = child::spawn("survives_sigint", root);
    let got_ready = pt_wait_file(&root.join("ready"));
    let killed = got_ready && pt_kill(child.id(), libc::SIGINT);
    std::thread::sleep(Duration::from_millis(50));
    write_file(&root.join("go"), "1");
    let status = child.wait().unwrap();
    assert!(got_ready, "{status}");
    assert!(killed);
    child::assert_exit(status, 0);
}

fn pt_exec(command: &str, path: &str) -> (u8, String) {
    let words = [&NO_COLOR[..], &[command, path]].concat();
    let (code, _, err) = exec_words(&pt_env(), false, &words);
    (code, err)
}

pub fn pt_child_quit_early(root: &Path) -> i32 {
    let command = pt_script(root, "quit.sh", "exit 0\n");
    pt_exec(&command, &path_of(&root.join("big.txt"))).0.into()
}

#[test]
fn exec_raw_words_propagates_non_zero_pager_exit_and_keeps_0_on_broken_pipe_early_quit() {
    let td = pt_tempdir();
    let root = td.path();
    let input = root.join("in.txt");
    write_file(&input, "hello\n");
    let fail_pager = pt_script(root, "fail.sh", "cat >/dev/null\nexit 7\n");
    assert_eq!(pt_exec(&fail_pager, &path_of(&input)).0, 1);

    write_file(&root.join("big.txt"), vec![0; 2_097_152]);
    child::run("quit_early", root);
}

#[test]
fn sink_open_pager_falls_back_to_stdout_when_sigint_guard_cannot_be_opened() {
    faults::SIGNALS.set(true);
    let mut out = Capture::default();
    let mut sink = sink_open_pager(&mut out, "/bin/sh -c true");
    faults::SIGNALS.set(false);
    assert!(!sink.pager_running());
    sink.write(b"x").unwrap();
    assert!(sink.close());
    assert_eq!(out.text(), "x");
}

/// What `read_fd_step` reports.
#[derive(Debug, PartialEq)]
enum ReadStep {
    Bytes,
    Eof,
    PagerExited,
    Failed,
}

fn read_step(reader: &mut Reader, buf: &mut Vec<u8>, sink: &mut Sink) -> ReadStep {
    match reader.read(buf, sink) {
        Wait::Ready(Ok(true)) => ReadStep::Bytes,
        Wait::Ready(Ok(false)) => ReadStep::Eof,
        Wait::Ready(Err(_)) => ReadStep::Failed,
        Wait::PagerExited => ReadStep::PagerExited,
    }
}

fn pipe_reader(pipe: PipeReader) -> Reader {
    Reader::new(OwnedFd::from(pipe).into())
}

pub fn pt_child_wait_readable(root: &Path) -> i32 {
    let fifo = pt_mkfifo(root, "probe.fifo");
    // False for `/dev/null`, and never blocks on a FIFO without a writer.
    if is_tty_path("/dev/null".as_ref()) || is_tty_path(fifo.as_ref()) {
        return 6;
    }
    // The end of a regular file is found at once while a pager stays alive.
    let reg = root.join("reg.txt");
    write_file(&reg, "x");
    let mut file = File::open(&reg).unwrap();
    file.read_exact(&mut [0]).unwrap();
    let cat = pt_script(root, "cat.sh", "cat >/dev/null\n");
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &cat);
    let step = read_step(&mut Reader::new(file), &mut Vec::new(), &mut sink);
    if !sink.close() || step != ReadStep::Eof {
        return 3;
    }
    // An idle, silent pipe returns once the pager exits.
    let (read, write) = io::pipe().unwrap();
    let exit = pt_script(root, "exit0.sh", "exit 0\n");
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &exit);
    let running = sink.pager_running();
    let step = read_step(&mut pipe_reader(read), &mut Vec::new(), &mut sink);
    let closed = sink.close();
    drop(write);
    if running && step == ReadStep::PagerExited && closed {
        0
    } else {
        5
    }
}

#[test]
fn read_fd_step_handles_regular_file_eof_idle_pipe_on_pager_exit_and_non_blocking_tty_probe() {
    child::run("wait_readable", pt_tempdir().path());
}

/// Render into a probe, check it against direct output, and tell whether anything was printed.
fn pt_probe_emits(
    data: &[u8],
    opts: Opts,
    ranges: &[LineRange],
    changes: &[ChangeKind],
) -> Result<bool, SinkErr> {
    let sgr = opts.sgr();
    let selection = Selection {
        ranges,
        highlight: &[],
        changes,
    };
    let mut probe = Probe::default();
    render_to(&mut probe, data, "t.txt", &opts.with(&sgr), &selection)?;
    let direct = bt_render_with(data, "t.txt", opts, &sgr, ranges, &[], changes);
    assert_eq!(probe.0, direct);
    Ok(!probe.0.is_empty())
}

#[test]
fn sink_probe_matches_exact_emitted_output_for_diff_ranges_squeeze_limit_0_and_overflow() {
    let data = b"1\n2\n3\n4\n5\n6\n7\n8\n9\n";
    // Index 0 is unused; lines 2 and 8 are modified.
    let mut changes = [ChangeKind::None; 10];
    (changes[2], changes[8]) = (ChangeKind::Modified, ChangeKind::Modified);
    let line = |start, end| [LineRange { start, end }];
    let mut opts = bt_opts(StyleFlags::default(), false, false, 80);
    opts.diff_only = true;
    opts.diff_context = 0;
    assert_eq!(pt_probe_emits(data, opts, &line(5, 5), &changes), Ok(false));
    assert_eq!(pt_probe_emits(data, opts, &line(8, 8), &changes), Ok(true));
    assert_eq!(pt_probe_emits(data, opts, &[], &[]), Ok(false));
    opts.diff_only = false;
    let past = line(20, 30);
    assert_eq!(pt_probe_emits(data, opts, &past, &[]), Ok(false));
    opts.color_enabled = true;
    assert_eq!(pt_probe_emits(b"\x00", opts, &past, &[]), Ok(true));

    let num_style = StyleFlags {
        numbers: true,
        ..StyleFlags::default()
    };
    let num_opts = bt_opts(num_style, false, true, 80);
    assert_eq!(pt_probe_emits(b"", num_opts, &[], &[]), Ok(false));
    assert_eq!(pt_probe_emits(b"one\n", num_opts, &past, &[]), Ok(false));
    assert_eq!(pt_probe_emits(b"\x00", num_opts, &past, &[]), Ok(true));

    // Blank input with `-s --squeeze-limit=0` prints nothing.
    let mut sq_opts = bt_opts(StyleFlags::default(), false, false, 80);
    sq_opts.squeeze_blank = true;
    sq_opts.squeeze_limit = 0;
    assert_eq!(pt_probe_emits(b"\n\n\n\r\n", sq_opts, &[], &[]), Ok(false));
    assert_eq!(pt_probe_emits(b"\nx\n", sq_opts, &[], &[]), Ok(true));

    // Empty input with `--style=header-filesize` and an unknown size prints nothing.
    let sz_style = StyleFlags {
        header_filesize: true,
        ..StyleFlags::default()
    };
    let sz_opts = bt_opts(sz_style, false, true, 80);
    assert_eq!(pt_probe_emits(b"", sz_opts, &[], &[]), Ok(false));

    // `IO_BUF_CAP` is the exact limit of a probe.
    let plain = bt_opts(StyleFlags::default(), false, false, 80);
    let run = |len| pt_probe_emits(&vec![b'a'; len], plain, &[], &[]);
    assert_eq!(run(IO_BUF_CAP), Ok(true));
    assert_eq!(run(IO_BUF_CAP + 1), Err(SinkErr::ProbeOverflow));
    assert_eq!(run(IO_BUF_CAP + 1024), Err(SinkErr::ProbeOverflow));
}

#[test]
fn should_page_inputs_disables_paging_for_tty_stdin_and_stdin_alias_paths() {
    let vars = TestEnv::default();
    let env = TermEnv {
        stdout_tty: true,
        width: 80,
        color_depth: ColorDepth::Ansi256,
    };
    let parse = |inputs: &[&str]| {
        let words = [&["--paging=always"], inputs].concat();
        bt_parse_cfg(&vars, &words)
    };
    let stdin = parse(&["-"]);
    assert!(should_page(&stdin, &env));
    assert!(!should_page_inputs(&stdin, &env, true));
    assert!(should_page_inputs(&stdin, &env, false));
    let mixed = parse(&["a.txt", "-"]);
    assert!(!should_page_inputs(&mixed, &env, true));
    assert!(should_page_inputs(&mixed, &env, false));
    for (path, want) in [
        ("//dev/fd/5", Some(5)),
        ("/dev/./fd/5", Some(5)),
        ("/dev/fd/5", Some(5)),
        ("/dev/stdin", Some(0)),
        ("/dev/stdout", Some(1)),
        ("/dev/stderr", Some(2)),
        ("/dev/fd/0", Some(0)),
        ("/dev/fd/2147483647", Some(2_147_483_647)),
        ("/proc/self/fd/12", Some(12)),
        ("/proc/thread-self/fd/0", Some(0)),
        ("dev/fd/0", None),
        ("/dev/fd/", None),
        ("/dev/fd/+0", None),
        ("/dev/fd/-1", None),
        ("/dev/fd/abc", None),
        ("/dev/fd/2147483648", None),
        ("/dev/fd/0/extra", None),
        ("/dev/fd/..", None),
        ("/dev/stdin/", None),
        ("/dev/stdout/", None),
        ("/dev/stderr/", None),
        ("/dev/fd/0/", None),
        ("/dev/fd/5/", None),
        ("/dev/stdin/.", None),
        ("/dev/fd/5/.", None),
        ("/proc/self/fd/12/", None),
        ("/proc/self/fd/0/.", None),
    ] {
        assert_eq!(fd_alias(path), want, "{path}");
    }
    for alias in [
        "/dev/stdin",
        "/dev/fd/0",
        "/proc/self/fd/0",
        "/proc/thread-self/fd/0",
    ] {
        let cfg = parse(&["a.txt", alias]);
        assert!(!should_page_inputs(&cfg, &env, true), "{alias}");
        assert!(should_page_inputs(&cfg, &env, false), "{alias}");
    }
    assert!(should_page_inputs(&parse(&["a.txt"]), &env, true));
}

#[test]
fn exec_raw_words_skips_pager_on_all_blank_s_squeeze_limit_0_input() {
    let td = pt_tempdir();
    let blanks = path_in(&td, "blanks.txt");
    write_file(&blanks, "\n\n\n");
    let words = [
        "-s",
        "--squeeze-limit=0",
        "--decorations=never",
        "--color=never",
        "--paging=always",
        "--pager",
        "/usr/bin/false",
        &path_of(&blanks),
    ];
    assert_eq!(exec_words(&pt_env(), false, &words).0, 0);
}

pub fn pt_child_fail_early(root: &Path) -> i32 {
    let command = pt_script(root, "fail7.sh", "exit 7\n");
    let (code, err) = pt_exec(&command, &path_of(&root.join("big.txt")));
    write_file(&root.join("stderr.txt"), err);
    code.into()
}

#[test]
fn exec_raw_words_propagates_non_zero_pager_exit_on_broken_pipe_without_spurious_stderr() {
    let td = pt_tempdir();
    let root = td.path();
    write_file(&root.join("big.txt"), vec![0; 2_097_152]);
    child::assert_exit(child::spawn("fail_early", root).wait().unwrap(), 1);
    assert_eq!(pt_read(root, "stderr.txt"), "");
}

pub fn pt_child_sigpipe_pager(root: &Path) -> i32 {
    pt_signal(libc::SIGPIPE, libc::SIG_DFL);
    let command = pt_script(root, "sigpipe.sh", "kill -PIPE $$; exit 7");
    let mut out = io::sink();
    let sink = sink_open_pager(&mut out, &command);
    let running = sink.pager_running();
    i32::from(!(sink.close() && running))
}

/// Page `inputs` through the script `name`, with plain output.
fn pt_page(command: &str, inputs: &[String]) -> i32 {
    let flags = ["--paging", "always", "--pager", command];
    let mut words = [&flags[..], &["-p", "--color", "never"]].concat();
    words.extend(inputs.iter().map(|s| &**s));
    exec_words(&pt_env(), false, &words).0.into()
}

pub fn pt_child_blocked_sigchld(root: &Path) -> i32 {
    pt_signal(libc::SIGCHLD, libc::SIG_DFL);
    pt_signal(libc::SIGINT, libc::SIG_DFL);
    pt_sigmask(libc::SIG_UNBLOCK, libc::SIGINT);
    pt_sigmask(libc::SIG_BLOCK, libc::SIGCHLD);
    let command = pt_script(root, "sleep.sh", "PATH=/usr/bin:/bin sleep 0.08\n");
    let inputs = ["first.txt", "never.fifo"].map(|n| path_of(&root.join(n)));
    let code = pt_page(&command, &inputs);
    if code != 0 {
        return code;
    }
    if !pt_sig_is_blocked(libc::SIGCHLD) {
        return 12;
    }
    if pt_sig_handler(libc::SIGCHLD) != libc::SIG_DFL {
        return 13;
    }
    if pt_sig_is_blocked(libc::SIGINT) {
        return 14;
    }
    if pt_sig_handler(libc::SIGINT) != libc::SIG_DFL {
        return 15;
    }
    0
}

pub fn pt_child_ignored_sigchld(root: &Path) -> i32 {
    pt_signal(libc::SIGCHLD, libc::SIG_IGN);
    let marker = path_of(&root.join("ok.ran"));
    let body = format!("printf ran > '{marker}'\nexit 0\n");
    let command = pt_script(root, "ok.sh", &body);
    let code = pt_page(&command, &[path_of(&root.join("first.txt"))]);
    if code != 0 {
        return 20 + code;
    }
    if pt_sig_handler(libc::SIGCHLD) != libc::SIG_IGN {
        return 25;
    }
    0
}

#[test]
fn sink_close_handles_sigpipe_and_inherited_sigchld_sig_ign_and_poll_pager_restores_sigchld_mask() {
    let td = pt_tempdir();
    let root = td.path();
    child::run("sigpipe_pager", root);
    write_file(&root.join("first.txt"), "one\n");
    // A FIFO without a writer, and SIGCHLD blocked: the exit of the pager still ends the wait,
    // and the mask and both dispositions are restored.
    pt_mkfifo(root, "never.fifo");
    child::run("blocked_sigchld", root);
    // An inherited `SIG_IGN` must not lose the pager's status.
    child::run("ignored_sigchld", root);
    assert_eq!(pt_read(root, "ok.ran"), "ran");
}

pub fn pt_child_delayed_fifo(root: &Path) -> i32 {
    let out = path_of(&root.join("out.txt"));
    let command = pt_script(root, "pager.sh", &format!("cat > '{out}'\n"));
    let inputs = ["first.txt", "delayed.fifo"].map(|n| path_of(&root.join(n)));
    pt_page(&command, &inputs)
}

#[test]
fn exec_raw_words_in_poll_pager_reads_a_delayed_second_operand_fifo_without_dropping_it() {
    let td = pt_tempdir();
    let root = td.path();
    write_file(&root.join("first.txt"), "one\n");
    let fifo = pt_mkfifo(root, "delayed.fifo");
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "sleep 0.15; printf 'two\\n' > \"$0\"", &fifo])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let status = child::spawn("delayed_fifo", root).wait().unwrap();
    if !status.success() {
        writer.kill().unwrap();
    }
    writer.wait().unwrap();
    child::assert_exit(status, 0);
    assert_eq!(pt_read(root, "out.txt"), "one\ntwo\n");
}

/// A pipe whose read end does not block.
fn pt_nonblocking_pipe() -> (Reader, io::PipeWriter) {
    let (read, write) = io::pipe().unwrap();
    fcntl_setfl(&read, OFlags::NONBLOCK).unwrap();
    (pipe_reader(read), write)
}

pub fn pt_child_nonblocking_pipe(root: &Path) -> i32 {
    let (mut reader, mut write) = pt_nonblocking_pipe();
    let writer = std::thread::spawn(move || {
        write.write_all(b"first-").unwrap();
        std::thread::sleep(Duration::from_millis(80));
        write.write_all(b"second").unwrap();
    });
    let command = pt_script(root, "cat.sh", "cat >/dev/null\n");
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &command);
    let mut data = Vec::new();
    let end = loop {
        match read_step(&mut reader, &mut data, &mut sink) {
            ReadStep::Bytes => {}
            end => break end,
        }
    };
    let closed = sink.close();
    writer.join().unwrap();
    i32::from(!(end == ReadStep::Eof && closed && data == b"first-second"))
}

#[test]
fn read_fd_step_retries_eagain_on_a_nonblocking_pipe_with_delayed_chunks() {
    child::run("nonblocking_pipe", pt_tempdir().path());
}

#[test]
fn read_fd_step_rejects_pre_pager_fallthrough_and_retries_nonblocking_poll_pager_without_opening_pager()
 {
    // Without a pager in sight, an empty nonblocking pipe is an error.
    let (mut reader, _write) = pt_nonblocking_pipe();
    let mut out = io::sink();
    let mut sink = Sink::stdout(&mut out);
    let step = read_step(&mut reader, &mut Vec::new(), &mut sink);
    assert_eq!(step, ReadStep::Failed);
    assert!(sink.close());

    let (mut reader, mut write) = pt_nonblocking_pipe();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        write.write_all(b"hi\n").unwrap();
    });
    let mut out = io::sink();
    let mut sink = Sink::stdout(&mut out);
    sink.want_pager(None, PATH.into());
    let mut data = Vec::new();
    let step = read_step(&mut reader, &mut data, &mut sink);
    writer.join().unwrap();
    assert_eq!(step, ReadStep::Bytes);
    assert_eq!(data, b"hi\n");
    assert!(sink.pager_wanted() && !sink.pager_running());
    assert!(sink.close());
}

#[test]
fn out_sink_needs_abort_keeps_child_parked_until_sink_close_aborts_it() {
    let td = pt_tempdir();
    let body = "PATH=/usr/bin:/bin; exec sleep 10 >/dev/null 2>&1\n";
    let command = pt_script(td.path(), "hold.sh", body);
    let mut out = io::sink();
    let mut sink = sink_open_pager(&mut out, &command);
    let pager = sink.pager.as_mut().unwrap();
    let pid = pager.child.id();
    pager.needs_abort = true;
    assert_eq!(sink.write(b"x"), Err(SinkErr::Io));
    // Still running and unreaped: `write` does not end it.
    assert!(sink.pager_running());
    assert!(!watch::has_exited(pid));
    assert!(!sink.close());
}
