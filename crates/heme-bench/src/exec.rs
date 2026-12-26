//! Launching and measuring one child: spawn, optional stdout drain, and `wait4` accounting.
use crate::binary::os_text;
use crate::isa::status_code;
use crate::parity::{Digest, Hasher};
use crate::types::HwSample;
use std::ffi::{CStr, CString};
use std::fs::File;
use std::io::{Error as IoError, ErrorKind, Read};
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

/// Monotonic nanoseconds that pause during sleep, on the same clock Blood's tools use.
pub fn now_ns() -> u64 {
    #[cfg(target_os = "macos")]
    const CLOCK: libc::clockid_t = libc::CLOCK_UPTIME_RAW;
    #[cfg(not(target_os = "macos"))]
    const CLOCK: libc::clockid_t = libc::CLOCK_MONOTONIC;
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid, writable timespec.
    unsafe { libc::clock_gettime(CLOCK, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

/// Our environment as `KEY=VALUE` entries, byte for byte.
pub fn inherited_env() -> Vec<Vec<u8>> {
    std::env::vars_os()
        .map(|(k, v)| {
            let mut e = k.into_vec();
            e.push(b'=');
            e.extend(v.into_vec());
            e
        })
        .collect()
}

pub enum Stdout<'a> {
    Null,
    /// Read to the end and discard, inside the timed interval.
    Drain,
    Hash(&'a mut Hasher),
}

pub struct Launch<'a> {
    /// Program to execute: a path, or a bare name that `posix_spawnp` looks up on our `PATH`.
    pub program: &'a str,
    pub argv: &'a [String],
    /// `KEY=VALUE` entries, converted once for all launches.
    pub env: &'a [CString],
    pub stdin: &'a str,
    pub cwd: Option<&'a str>,
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub exit_code: i32,
    pub peak_rss: u64,
    pub user_ns: u64,
    pub sys_ns: u64,
    pub minor: u64,
    pub major: u64,
    pub vcsw: u64,
    pub icsw: u64,
}

pub struct Outcome {
    pub usage: Usage,
    pub wall_ns: u64,
    pub stdout_bytes: u64,
    pub digest: Digest,
    pub hw: Option<HwSample>,
}

/// Which step failed.
#[derive(Debug)]
pub enum Error {
    /// Preparing the child's descriptors and directory.
    Init(IoError),
    Pipe(IoError),
    Spawn(IoError),
    Read(IoError),
    Wait(IoError),
}

/// Maps one `wait4` result to a sample's fields.
pub fn rusage_to_reaped(status: ExitStatus, ru: &libc::rusage) -> Usage {
    let ns = |t: libc::timeval| t.tv_sec as u64 * 1_000_000_000 + t.tv_usec as u64 * 1000;
    // macOS reports bytes, Linux KiB.
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    Usage {
        exit_code: status_code(status),
        peak_rss: ru.ru_maxrss as u64 * unit,
        user_ns: ns(ru.ru_utime),
        sys_ns: ns(ru.ru_stime),
        minor: ru.ru_minflt as u64,
        major: ru.ru_majflt as u64,
        vcsw: ru.ru_nvcsw as u64,
        icsw: ru.ru_nivcsw as u64,
    }
}

/// `wait4` for exactly this child.
fn reap(pid: libc::pid_t) -> std::io::Result<Usage> {
    let mut status = 0;
    // SAFETY: an all-zero rusage is a valid value of this plain C struct.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: both out-pointers refer to live locals of the right type.
        if unsafe { libc::wait4(pid, &mut status, 0, &mut ru) } >= 0 {
            return Ok(rusage_to_reaped(ExitStatus::from_raw(status), &ru));
        }
        let e = IoError::last_os_error();
        if e.kind() != ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// What the child opens for itself between `fork` and `exec`. Nothing is opened in the parent, so
/// a launch costs one system call here.
struct Actions(libc::posix_spawn_file_actions_t);

impl Actions {
    fn new(stdin: &CStr, pipe: Option<i32>, cwd: Option<&CStr>) -> std::io::Result<Actions> {
        let check = |rc: i32| match rc {
            0 => Ok(()),
            _ => Err(IoError::from_raw_os_error(rc)),
        };
        let mut raw = MaybeUninit::uninit();
        // SAFETY: `raw` is a valid out-pointer.
        check(unsafe { libc::posix_spawn_file_actions_init(raw.as_mut_ptr()) })?;
        // SAFETY: the call above succeeded, so `raw` is initialized.
        let mut a = Actions(unsafe { raw.assume_init() });
        let null = c"/dev/null";
        // SAFETY: `a.0` is initialized; the C library copies the paths, which are NUL-terminated.
        unsafe {
            let open = libc::posix_spawn_file_actions_addopen;
            check(open(&mut a.0, 0, stdin.as_ptr(), libc::O_RDONLY, 0))?;
            check(match pipe {
                Some(fd) => libc::posix_spawn_file_actions_adddup2(&mut a.0, fd, 1),
                None => open(&mut a.0, 1, null.as_ptr(), libc::O_WRONLY, 0),
            })?;
            check(open(&mut a.0, 2, null.as_ptr(), libc::O_WRONLY, 0))?;
            if let Some(d) = cwd {
                check(libc::posix_spawn_file_actions_addchdir_np(
                    &mut a.0,
                    d.as_ptr(),
                ))?;
            }
        }
        Ok(a)
    }
}

impl Drop for Actions {
    fn drop(&mut self) {
        // SAFETY: `new` initialized the value and nothing else destroys it.
        unsafe { libc::posix_spawn_file_actions_destroy(&mut self.0) };
    }
}

pub fn c_string(s: &str) -> std::io::Result<CString> {
    CString::new(s).map_err(|_| IoError::from_raw_os_error(libc::EINVAL))
}

/// A NULL-terminated pointer table for `exec`; `items` must outlive its use.
pub fn pointers(items: &[CString]) -> Vec<*mut libc::c_char> {
    let last = std::iter::once(std::ptr::null_mut());
    items
        .iter()
        .map(|s| s.as_ptr().cast_mut())
        .chain(last)
        .collect()
}

/// `(read, write)` ends that no other child inherits.
fn cloexec_pipe() -> std::io::Result<(File, File)> {
    let (r, w) = std::io::pipe()?;
    Ok((
        File::from(std::os::fd::OwnedFd::from(r)),
        File::from(std::os::fd::OwnedFd::from(w)),
    ))
}

impl Launch<'_> {
    /// The C strings of `argv`.
    pub fn args(&self) -> std::io::Result<Vec<CString>> {
        self.argv.iter().map(|a| c_string(a)).collect()
    }

    /// Runs the child once. Everything that can be prepared is prepared before the clock starts,
    /// and torn down after it stops.
    pub fn run(&self, out: Stdout, hw: Option<&crate::hw::Counters>) -> Result<Outcome, Error> {
        let (mut reader, writer) = match out {
            Stdout::Null => (None, None),
            _ => cloexec_pipe()
                .map(|(r, w)| (Some(r), Some(w)))
                .map_err(Error::Pipe)?,
        };
        let prepare = || {
            let cwd = self.cwd.map(c_string).transpose()?;
            let fd = writer.as_ref().map(File::as_raw_fd);
            let actions = Actions::new(&c_string(self.stdin)?, fd, cwd.as_deref())?;
            Ok((actions, c_string(self.program)?, self.args()?))
        };
        let (actions, program, args) = prepare().map_err(Error::Init)?;
        let (argv, envp) = (pointers(&args), pointers(self.env));
        let mut buf = match out {
            Stdout::Null => vec![],
            _ => vec![0u8; 1 << 16],
        };
        let mut hasher = match out {
            Stdout::Hash(h) => Some(h),
            _ => None,
        };
        let before = hw.map(crate::hw::Counters::snapshot);
        let t0 = now_ns();
        let mut pid = 0;
        // SAFETY: every pointer refers to a live, NUL-terminated string or NULL-terminated table.
        // NULL attributes make the child inherit our signal state unchanged.
        let rc = unsafe {
            libc::posix_spawnp(
                &mut pid,
                program.as_ptr(),
                &actions.0,
                std::ptr::null(),
                argv.as_ptr(),
                envp.as_ptr(),
            )
        };
        // Our copy of the write end would keep the pipe from ever reaching its end.
        drop(writer);
        if rc != 0 {
            return Err(Error::Spawn(IoError::from_raw_os_error(rc)));
        }
        let mut read = Ok(());
        let mut total = 0;
        if let Some(pipe) = &mut reader {
            read = loop {
                match pipe.read(&mut buf) {
                    Ok(0) => break Ok(()),
                    Ok(n) => {
                        total += n as u64;
                        if let Some(h) = &mut hasher {
                            h.push(&buf[..n]);
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(e) => break Err(Error::Read(e)),
                }
            };
        }
        drop(reader);
        let usage = reap(pid);
        let wall_ns = now_ns().saturating_sub(t0);
        let after = hw.map(crate::hw::Counters::snapshot);
        read?;
        Ok(Outcome {
            usage: usage.map_err(Error::Wait)?,
            wall_ns,
            stdout_bytes: total,
            digest: hasher.map(Hasher::finish).unwrap_or_default(),
            hw: before.zip(after).and_then(|(b, a)| crate::hw::diff(&a, &b)),
        })
    }
}

/// The message for a program that could not be started. `direct` means no shell was involved.
pub fn spawn_error(raw: &str, prog: &str, e: &IoError, direct: bool) -> String {
    let why = os_text(e);
    let missing = e.raw_os_error() == Some(libc::ENOENT);
    if missing && direct && crate::shell::has_operators(raw) {
        format!(
            "failed to spawn '{prog}' ({why}) — hint: pass `--shell sh` to run shell pipelines or redirections"
        )
    } else {
        format!("failed to spawn '{prog}': {why}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str, out: Stdout) -> Outcome {
        let argv = ["sh".to_string(), "-c".into(), script.into()];
        let l = Launch {
            program: "/bin/sh",
            argv: &argv,
            env: &[c"X=y z".into()],
            stdin: "/dev/null",
            cwd: Some("/"),
        };
        l.run(out, None).unwrap()
    }

    #[test]
    fn exit_codes_signals_and_usage() {
        assert_eq!(sh("exit 7", Stdout::Null).usage.exit_code, 7);
        let o = sh("kill -TERM $$", Stdout::Null);
        assert_eq!(o.usage.exit_code, -libc::SIGTERM);
        assert!(o.usage.peak_rss > 0 && o.wall_ns > 0);
    }

    #[test]
    fn child_sees_requested_environment_and_directory() {
        let mut h = Hasher::new(false, false);
        let o = sh("printf '%s %s' \"$X\" \"$PWD\"", Stdout::Hash(&mut h));
        assert_eq!(o.stdout_bytes, 5);
        assert_eq!(o.digest, *blake3::hash(b"y z /").as_bytes());
    }

    #[test]
    fn output_larger_than_a_pipe_is_drained() {
        let o = sh("head -c 300000 /dev/zero", Stdout::Drain);
        assert_eq!((o.stdout_bytes, o.usage.exit_code), (300_000, 0));
    }
}
