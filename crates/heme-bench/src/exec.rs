//! Launching and measuring one child: spawn, optional stdout drain, and `wait4` accounting.
use crate::binary::os_text;
use crate::isa::status_code;
use crate::parity::{Digest, Hasher};
use crate::types::HwSample;
use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus, Stdio};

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

pub fn inherited_env() -> Vec<String> {
    std::env::vars_os()
        .map(|(k, v)| {
            let mut e = k.into_vec();
            e.push(b'=');
            e.extend(v.into_vec());
            OsString::from_vec(e).to_string_lossy().into_owned()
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
    /// Program to execute: a path, or a bare name to look up on our own `PATH`.
    pub program: &'a str,
    pub argv: &'a [String],
    pub env: &'a [(OsString, OsString)],
    pub stdin: &'a str,
    pub cwd: Option<&'a str>,
}

#[derive(Default, Clone, Copy)]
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

/// Which step failed, with the OS message.
pub enum Error {
    /// Opening the child's stdin or entering its directory.
    Setup(String),
    /// `true` when the program was not found.
    Spawn(String, bool),
    Read(String),
    Wait(String),
}

/// `wait4` for exactly this child.
fn reap(child: &Child) -> std::io::Result<Usage> {
    let mut status = 0;
    // SAFETY: an all-zero rusage is a valid value of this plain C struct.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    loop {
        // SAFETY: both out-pointers refer to live locals of the right type.
        let r = unsafe { libc::wait4(child.id() as i32, &mut status, 0, &mut ru) };
        if r >= 0 {
            break;
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != ErrorKind::Interrupted {
            return Err(e);
        }
    }
    let ns = |t: libc::timeval| t.tv_sec as u64 * 1_000_000_000 + t.tv_usec as u64 * 1000;
    // macOS reports bytes, Linux KiB.
    let unit = if cfg!(target_os = "macos") { 1 } else { 1024 };
    Ok(Usage {
        exit_code: status_code(ExitStatus::from_raw(status)),
        peak_rss: ru.ru_maxrss as u64 * unit,
        user_ns: ns(ru.ru_utime),
        sys_ns: ns(ru.ru_stime),
        minor: ru.ru_minflt as u64,
        major: ru.ru_majflt as u64,
        vcsw: ru.ru_nvcsw as u64,
        icsw: ru.ru_nivcsw as u64,
    })
}

impl Launch<'_> {
    pub fn command(&self) -> std::io::Result<Command> {
        // Looked up here, on our PATH: `Command` would search the child's.
        let path = std::env::var("PATH").unwrap_or_default();
        let found = crate::binary::resolve_exec(self.program, &path);
        let mut cmd = Command::new(found.as_deref().unwrap_or(self.program));
        cmd.arg0(&self.argv[0])
            .args(&self.argv[1..])
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(File::open(self.stdin)?)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(d) = self.cwd {
            cmd.current_dir(d);
        }
        Ok(cmd)
    }

    /// Runs the child once. Everything that can be prepared is prepared before the clock starts.
    pub fn run(&self, out: Stdout, hw: Option<&crate::hw::Counters>) -> Result<Outcome, Error> {
        let mut cmd = self.command().map_err(|e| Error::Setup(os_text(&e)))?;
        let mut buf = vec![];
        if !matches!(out, Stdout::Null) {
            cmd.stdout(Stdio::piped());
            buf = vec![0u8; 1 << 16];
        }
        let mut hasher = match out {
            Stdout::Hash(h) => Some(h),
            _ => None,
        };
        let before = hw.map(crate::hw::Counters::snapshot);
        let t0 = now_ns();
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Spawn(os_text(&e), e.raw_os_error() == Some(libc::ENOENT)))?;
        let mut read = Ok(());
        let mut total = 0;
        if let Some(mut pipe) = child.stdout.take() {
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
                    Err(e) => break Err(Error::Read(os_text(&e))),
                }
            };
        }
        let usage = reap(&child);
        let wall_ns = now_ns().saturating_sub(t0);
        let after = hw.map(crate::hw::Counters::snapshot);
        read?;
        Ok(Outcome {
            usage: usage.map_err(|e| Error::Wait(os_text(&e)))?,
            wall_ns,
            stdout_bytes: total,
            digest: hasher.map(Hasher::finish).unwrap_or_default(),
            hw: before.zip(after).and_then(|(b, a)| crate::hw::diff(&a, &b)),
        })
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
            env: &[("X".into(), "y z".into())],
            stdin: "/dev/null",
            cwd: Some("/"),
        };
        l.run(out, None).ok().unwrap()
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
