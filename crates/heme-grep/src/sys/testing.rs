//! What only the tests need of `std.sys`: child processes, more file operations, and what a test
//! replaces for its own thread, such as environment variables.
use super::*;
use std::process::Stdio as PStdio;
use std::time::Duration as StdDuration;

thread_local! {
    /// Variables a test sets for its own thread; the process environment is shared.
    pub static TEST_ENV: std::cell::RefCell<Option<std::collections::HashMap<String, String>>> =
        const { std::cell::RefCell::new(None) };
    static TEST_STDERR: std::cell::RefCell<std::sync::Arc<std::sync::Mutex<Vec<u8>>>> =
        std::cell::RefCell::default();
    /// What `is_tty` says about standard output, when a test decides that.
    pub static TEST_TTY: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}
/// What a test set `name` to, if it replaced the environment of its thread.
pub fn test_env_var(name: &str) -> Option<Option<String>> {
    TEST_ENV.with_borrow(|e| e.as_ref().map(|m| m.get(name).cloned()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenHow {
    Read,
    Truncate,
    CreateNew,
}
pub fn write_text(path: &str, text: &str) -> Res<()> {
    Fs::write(path, text.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    pub kind: FileKind,
    pub len: usize,
    pub mode: u16,
}

impl Fs {
    pub fn stat(path: &str) -> Res<Stat> {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(path).map_err(fault(path))?;
        Ok(Stat {
            kind: FileKind::of_mode(m.mode()),
            len: m.len() as usize,
            mode: m.mode() as u16,
        })
    }
    pub fn read(path: &str) -> Res<Vec<u8>> {
        std::fs::read(path).map_err(fault(path))
    }
    pub fn write_all(fd: &Fd, bytes: &[u8]) -> Res<()> {
        let r = os::write_all(fd, bytes);
        r.map_err(|e| fault("")(std::io::Error::from_raw_os_error(e.code)))
    }
    pub fn write_atomic_os(path: &crate::path::OsPath, bytes: &[u8]) -> Res<()> {
        let p = path.std_path();
        std::fs::write(p, bytes).map_err(fault(&path.display_safe()))
    }
    pub fn open(path: &str, how: OpenHow) -> Res<Fd> {
        let mut o = std::fs::File::options();
        match how {
            OpenHow::Read => o.read(true),
            OpenHow::Truncate => o.write(true).create(true).truncate(true),
            OpenHow::CreateNew => o.write(true).create_new(true),
        };
        let f = o.open(path).map_err(fault(path))?;
        Ok(os::from_raw(std::os::fd::IntoRawFd::into_raw_fd(f)))
    }
    pub fn create_dir(path: &str) -> Res<()> {
        std::fs::create_dir(path).map_err(fault(path))
    }
    pub fn create_dir_mode_os(path: &crate::path::OsPath, mode: u32) -> Res<()> {
        let mut b = std::fs::DirBuilder::new();
        std::os::unix::fs::DirBuilderExt::mode(&mut b, mode);
        b.create(path.std_path())
            .map_err(fault(&path.display_safe()))
    }
    pub fn make_dir_all(path: &str) -> Res<()> {
        std::fs::create_dir_all(path).map_err(fault(path))
    }
    pub fn exists(path: &str) -> Res<bool> {
        std::fs::exists(path).map_err(fault(path))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code { code: u8 },
    Signal { number: u8 },
    Unknown,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stream {
    Capture,
    Null,
    File { path: String, append: bool },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub stdout: Stream,
    pub stderr: Stream,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub status: Exit,
    pub stdout: String,
    pub stderr: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BytesOutput {
    pub status: Exit,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub truncated: bool,
}
pub fn command(program: &str) -> Command {
    Command {
        program: program.to_string(),
        args: vec![],
        cwd: String::new(),
        stdout: Stream::Capture,
        stderr: Stream::Capture,
    }
}
pub fn arg(cmd: &mut Command, a: &str) {
    cmd.args.push(a.to_string());
}
pub fn in_dir(cmd: &mut Command, cwd: &str) {
    cmd.cwd = cwd.to_string();
}
fn exit_of(s: std::process::ExitStatus) -> Exit {
    use std::os::unix::process::ExitStatusExt;
    match (s.code(), s.signal()) {
        (Some(c), _) => Exit::Code { code: c as u8 },
        (_, Some(n)) => Exit::Signal { number: n as u8 },
        _ => Exit::Unknown,
    }
}
fn stream(s: &Stream) -> std::io::Result<PStdio> {
    Ok(match s {
        Stream::Capture => PStdio::piped(),
        Stream::Null => PStdio::null(),
        Stream::File { path, append } => {
            let mut o = std::fs::File::options();
            o.create(true).append(*append).write(true).truncate(!append);
            o.open(path)?.into()
        }
    })
}
/// Runs `cmd` and keeps at most `limit` bytes of its output, or all of it for zero.
pub fn run_bytes(cmd: &Command, limit: usize) -> Res<BytesOutput> {
    let limit = if limit == 0 { usize::MAX >> 1 } else { limit };
    let go = || {
        let mut c = std::process::Command::new(&cmd.program);
        c.args(&cmd.args)
            .stdin(PStdio::null())
            .stdout(stream(&cmd.stdout)?)
            .stderr(stream(&cmd.stderr)?);
        if !cmd.cwd.is_empty() {
            c.current_dir(&cmd.cwd);
        }
        let mut child = c.spawn()?;
        let mut err = child.stderr.take();
        let stderr = std::thread::spawn(move || {
            let mut v = vec![];
            let r = err.as_mut().map_or(Ok(0), |e| e.read_to_end(&mut v));
            r.map(|_| v)
        });
        let (mut stdout, mut truncated) = (vec![], false);
        if let Some(out) = child.stdout.take() {
            out.take(limit as u64 + 1).read_to_end(&mut stdout)?;
            truncated = stdout.len() > limit;
            stdout.truncate(limit);
        }
        if truncated {
            child.kill()?;
        }
        Ok(BytesOutput {
            status: exit_of(child.wait()?),
            stdout,
            stderr: stderr.join().unwrap()?,
            truncated,
        })
    };
    go().map_err(fault(&cmd.program))
}
/// Runs `cmd` until it exits, even when a process that it left behind still holds its output.
fn run_to_files(cmd: &Command) -> Res<BytesOutput> {
    let go = || {
        let (mut out, mut err) = (tempfile::tempfile()?, tempfile::tempfile()?);
        let mut c = std::process::Command::new(&cmd.program);
        c.args(&cmd.args).stdin(PStdio::null());
        c.stdout(match &cmd.stdout {
            Stream::Capture => out.try_clone()?.into(),
            other => stream(other)?,
        });
        c.stderr(match &cmd.stderr {
            Stream::Capture => err.try_clone()?.into(),
            other => stream(other)?,
        });
        if !cmd.cwd.is_empty() {
            c.current_dir(&cmd.cwd);
        }
        let status = exit_of(c.status()?);
        let read = |f: &mut std::fs::File| {
            let mut v = vec![];
            std::io::Seek::rewind(f)?;
            f.read_to_end(&mut v).map(|_| v)
        };
        Ok(BytesOutput {
            status,
            stdout: read(&mut out)?,
            stderr: read(&mut err)?,
            truncated: false,
        })
    };
    go().map_err(fault(&cmd.program))
}
pub struct Process;
impl Process {
    /// Runs `cmd` and returns its output, whatever its exit status.
    pub fn run_status(cmd: &Command) -> Res<Output> {
        let o = run_to_files(cmd)?;
        Ok(Output {
            status: o.status,
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        })
    }
    pub fn run(cmd: &Command) -> Res<Output> {
        Process::run_status(cmd)
    }
}
pub fn run_batch(cmds: &[Command], _width: usize) -> Res<Vec<Output>> {
    cmds.iter().map(Process::run_status).collect()
}
#[derive(Clone, Copy, Debug)]
pub struct Clock;
impl Clock {
    pub fn sleep(d: StdDuration) {
        std::thread::sleep(d);
    }
}

/// Sets variables of the environment that a test gave its thread.
pub struct EnvTest;
impl EnvTest {
    pub fn set(name: &str, value: &str) {
        TEST_ENV.with_borrow_mut(|e| {
            let vars = e.as_mut().expect("the test replaced its environment");
            vars.insert(name.to_string(), value.to_string());
        });
    }
}
/// What a test replaced, for the workers that its thread starts.
#[derive(Clone)]
pub struct TestScope {
    env: Option<std::collections::HashMap<String, String>>,
    tty: Option<bool>,
    stderr: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}
impl TestScope {
    pub fn current() -> TestScope {
        TestScope {
            env: TEST_ENV.with_borrow(Clone::clone),
            tty: TEST_TTY.get(),
            stderr: TEST_STDERR.with_borrow(Clone::clone),
        }
    }
    pub fn enter(&self) {
        TEST_ENV.set(self.env.clone());
        TEST_TTY.set(self.tty);
        TEST_STDERR.set(self.stderr.clone());
    }
}
/// What a test wrote to standard error.
pub struct StdioCapture;
impl StdioCapture {
    pub(super) fn with<R>(f: impl FnOnce(&mut Vec<u8>) -> R) -> R {
        TEST_STDERR.with_borrow(|b| f(&mut b.lock().unwrap()))
    }
    pub fn clear_stderr() {
        StdioCapture::with(Vec::clear);
    }
    pub fn stderr_text() -> Result<String, crate::Malformed> {
        StdioCapture::with(|b| crate::to_str(b))
    }
}

pub struct ProcSys;
impl ProcSys {
    pub fn kill(pid: i32, sig: i32) -> i32 {
        // SAFETY: a signal to a process of the test's own cannot touch memory.
        unsafe { libc::kill(pid, sig) }
    }
}
impl CStat {
    /// A `stat` with these times and nothing else.
    pub fn with_times(
        access: Timespec,
        modify: Timespec,
        change: Timespec,
        birth: Timespec,
    ) -> CStat {
        let mut st = zero_stat();
        (st.0.st_atime, st.0.st_atime_nsec) = (access.sec as _, access.nsec as _);
        (st.0.st_mtime, st.0.st_mtime_nsec) = (modify.sec as _, modify.nsec as _);
        (st.0.st_ctime, st.0.st_ctime_nsec) = (change.sec as _, change.nsec as _);
        #[cfg(target_os = "macos")]
        {
            (st.0.st_birthtime, st.0.st_birthtime_nsec) = (birth.sec as _, birth.nsec as _);
        }
        let _ = birth;
        st
    }
}
/// [`enable_vt_if_console`] for standard output.
pub fn enable_vt_out() -> bool {
    enable_vt_if_console(1)
}
