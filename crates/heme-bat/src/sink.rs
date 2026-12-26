//! Where output goes: standard output, a pager, or a bounded probe that finds out whether an
//! input prints anything before a pager starts for it.
use crate::types::{IO_BUF_CAP, is_ascii_space};
use crate::watch::Watch;
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const DEFAULT_PAGER: &str = "less --RAW-CONTROL-CHARS --quit-if-one-screen --no-init";
/// `write(2)` rejects sizes above `INT_MAX` on macOS.
const MAX_WRITE: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SinkErr {
    /// The reader went away, which ends the run quietly.
    BrokenPipe,
    Io,
    /// A probe is full: open the pager and render again.
    ProbeOverflow,
}

impl From<io::Error> for SinkErr {
    fn from(e: io::Error) -> Self {
        if e.kind() == ErrorKind::BrokenPipe {
            SinkErr::BrokenPipe
        } else {
            SinkErr::Io
        }
    }
}

/// Receives what the renderer produces.
pub trait Output {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkErr>;
}

/// Buffers up to `IO_BUF_CAP` bytes without writing anything.
#[derive(Default)]
pub struct Probe(pub Vec<u8>);

impl Output for Probe {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkErr> {
        if bytes.len() > IO_BUF_CAP || self.0.len() > IO_BUF_CAP - bytes.len() {
            return Err(SinkErr::ProbeOverflow);
        }
        self.0.extend_from_slice(bytes);
        Ok(())
    }
}

pub struct Pager {
    pub child: Child,
    /// Started by the first read or open that could block.
    watch: Option<Watch>,
    /// A write failed for another reason than a gone reader. The child is ended by `close`.
    pub needs_abort: bool,
    signals: Held,
}

pub struct Sink<'h> {
    out: &'h mut dyn Write,
    /// The pager to start before the first byte: its command and the `PATH` to find it on.
    wanted: Option<(Option<String>, String)>,
    pub pager: Option<Pager>,
    failed: bool,
}

impl<'h> Sink<'h> {
    pub fn stdout(out: &'h mut dyn Write) -> Self {
        Sink {
            out,
            wanted: None,
            pager: None,
            failed: false,
        }
    }

    pub fn want_pager(&mut self, command: Option<String>, path: String) {
        self.wanted = Some((command, path));
    }

    pub fn pager_wanted(&self) -> bool {
        self.wanted.is_some()
    }

    pub fn pager_running(&self) -> bool {
        self.pager.is_some()
    }

    /// Start the wanted pager. One that cannot be found or started leaves standard output.
    pub fn ensure_pager(&mut self) {
        if let Some((command, path)) = self.wanted.take() {
            self.pager = open_pager(command.as_deref(), &path);
        }
    }

    /// Checks the child without waiting.
    pub fn pager_exited(&mut self) -> bool {
        match &mut self.pager {
            Some(p) => !matches!(p.child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Make blocking calls of this thread fail with `EINTR` once the pager is gone.
    pub fn watch_pager(&mut self) -> io::Result<()> {
        if let Some(p) = &mut self.pager
            && p.watch.is_none()
        {
            p.watch = Some(Watch::start(p.child.id())?);
        }
        Ok(())
    }

    /// Stop paging before reading a terminal: a pager would compete for its keys.
    pub fn disable_pager(&mut self) {
        self.wanted = None;
        self.failed |= !self.finish_pager();
    }

    /// Close the pager's input and wait for it. Returns whether it ended well: with code 0, or
    /// by SIGPIPE because its own reader went away.
    fn finish_pager(&mut self) -> bool {
        let Some(p) = self.pager.take() else {
            return true;
        };
        let Pager {
            mut child,
            watch,
            needs_abort,
            signals,
        } = p;
        drop(watch);
        if needs_abort {
            let _ = child.kill();
        }
        // `wait` drops the child's stdin first.
        let status = child.wait();
        drop(signals);
        !needs_abort && status.is_ok_and(|s| s.success() || s.signal() == Some(libc::SIGPIPE))
    }

    pub fn close(mut self) -> bool {
        self.finish_pager() && !self.failed
    }
}

impl Output for Sink<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), SinkErr> {
        if bytes.is_empty() {
            return Ok(());
        }
        if let Some(p) = &mut self.pager {
            if p.needs_abort {
                return Err(SinkErr::Io);
            }
            let pipe = p.child.stdin.as_mut().ok_or(SinkErr::Io)?;
            return pipe.write_all(bytes).map_err(|e| {
                let e = SinkErr::from(e);
                p.needs_abort = e == SinkErr::Io;
                e
            });
        }
        for chunk in bytes.chunks(MAX_WRITE) {
            self.out.write_all(chunk)?;
        }
        Ok(())
    }
}

/// `--pager ""` or `BAT_PAGER=""`: page with nothing.
pub fn pager_is_blank(command: Option<&str>) -> bool {
    command.is_some_and(|c| c.chars().all(is_ascii_space))
}

/// The pager's program, resolved on `path`, and its arguments. Standard output and error, the
/// environment and the process group are the caller's: a pager in a group of its own would stop
/// with SIGTTIN when it reads the keyboard.
pub fn pager_command(command: Option<&str>, path: &str) -> Option<Command> {
    let mut words = command
        .unwrap_or(DEFAULT_PAGER)
        .split(is_ascii_space)
        .filter(|w| !w.is_empty());
    let mut cmd = Command::new(which(words.next()?, path)?);
    cmd.args(words).stdin(Stdio::piped());
    Some(cmd)
}

/// Start the pager, or `None` to print directly.
pub fn open_pager(command: Option<&str>, path: &str) -> Option<Pager> {
    let mut cmd = pager_command(command, path)?;
    // Before the spawn: handlers reset to the default in the child, so only the pager reacts to
    // Ctrl-C.
    let signals = Held::new()?;
    #[cfg(test)]
    if faults::SPAWN.get() {
        return None;
    }
    Some(Pager {
        child: cmd.spawn().ok()?,
        watch: None,
        needs_abort: false,
        signals,
    })
}

fn which(program: &str, path: &str) -> Option<PathBuf> {
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|p| executable(p));
    }
    std::env::split_paths(path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(program))
        .find(|p| executable(p))
}

extern "C" fn on_sigint(_: libc::c_int) {}

/// Signal dispositions replaced while a pager runs, and restored on drop.
struct Held {
    sigint: Option<libc::sigaction>,
    sigchld: Option<libc::sigaction>,
}

impl Held {
    fn new() -> Option<Self> {
        #[cfg(test)]
        if faults::SIGNALS.get() {
            return None;
        }
        let mut held = Held {
            sigint: None,
            sigchld: None,
        };
        // With an inherited `SIG_IGN` the kernel would reap the pager and lose its status.
        let old = disposition(libc::SIGCHLD)?;
        if old.sa_sigaction == libc::SIG_IGN || old.sa_flags & libc::SA_NOCLDWAIT != 0 {
            held.sigchld = Some(replace(libc::SIGCHLD, libc::SIG_DFL)?);
        }
        // A caller that ignores SIGINT keeps ignoring it, and so does the pager.
        if disposition(libc::SIGINT)?.sa_sigaction != libc::SIG_IGN {
            let handler = on_sigint as *const () as libc::sighandler_t;
            held.sigint = Some(replace(libc::SIGINT, handler)?);
        }
        Some(held)
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        for (signal, old) in [(libc::SIGINT, self.sigint), (libc::SIGCHLD, self.sigchld)] {
            if let Some(old) = old {
                // SAFETY: restores a disposition that `sigaction` returned.
                unsafe { libc::sigaction(signal, &old, std::ptr::null_mut()) };
            }
        }
    }
}

/// The current disposition of `signal`.
pub fn disposition(signal: libc::c_int) -> Option<libc::sigaction> {
    // SAFETY: a null new action only reads into the initialized local.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        (libc::sigaction(signal, std::ptr::null(), &mut old) == 0).then_some(old)
    }
}

fn replace(signal: libc::c_int, handler: libc::sighandler_t) -> Option<libc::sigaction> {
    // SAFETY: `handler` is SIG_DFL or the empty `on_sigint`, which is async-signal-safe, and both
    // structs are initialized locals.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = handler;
        new.sa_flags = libc::SA_RESTART;
        (libc::sigaction(signal, &new, &mut old) == 0).then_some(old)
    }
}

/// Failures a test can ask for on its own thread.
#[cfg(test)]
pub mod faults {
    use std::cell::Cell;
    thread_local! {
        pub static SPAWN: Cell<bool> = const { Cell::new(false) };
        pub static SIGNALS: Cell<bool> = const { Cell::new(false) };
    }
}
