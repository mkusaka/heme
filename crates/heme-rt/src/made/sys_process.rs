//! Translated from `std.sys.process`.
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/sys.blood
/// Runs `cmd` and returns its status as data. Use [[std.sys.Process.run]] to require exit code zero.
pub fn run_status(cmd: &Command) -> Result<Output, IoError> {
    match PROCESS.active() {
        Some(layer) => layer.run_status(cmd),
        None => SystemProcess.run_status(cmd),
    }
}
/// The running program's own path as the platform states it (`std.os.self_path`).
pub fn self_path() -> Result<Str, IoError> {
    match PROCESS.active() {
        Some(layer) => layer.self_path(),
        None => SystemProcess.self_path(),
    }
}
/// This process's id (`getpid`).
pub fn pid() -> u32 {
    match PROCESS.active() {
        Some(layer) => layer.pid(),
        None => SystemProcess.pid(),
    }
}
/// Sends `sig` to process `pid`: `0` asks only whether it exists, which is how a caller
/// holding a pid it wrote earlier tells a live writer from one that exited (`ESRCH`). A pid
/// of `0` or above `INT_MAX` would signal a process group, so it fails `EINVAL` instead. On
/// Windows, non-zero signals in `1..=255` terminate `pid` via `TerminateProcess` with
/// `0xC000_0009` (`SIGKILL`) or a customer-defined NTSTATUS sentinel (`0xE042_4C00 + sig`,
/// not `128 + sig`) decoded back to `Exit.Signal` on wait; values outside `0..=255` fail
/// `EINVAL`.
pub fn kill(pid: u64, sig: i32) -> Result<(), Errno> {
    match PROCESS.active() {
        Some(layer) => layer.kill(pid, sig),
        None => SystemProcess.kill(pid, sig),
    }
}
/// Makes `SIGPIPE` ignored by this process, so writing to a pipe no one reads fails `EPIPE`
/// at the write instead of ending the process. A failure leaves the disposition as it was and
/// is dropped, which is what every caller can do about it.
pub fn ignore_sigpipe() {
    match PROCESS.active() {
        Some(layer) => layer.ignore_sigpipe(),
        None => SystemProcess.ignore_sigpipe(),
    }
}
/// Ends the process with exit status `code`. The machine layer never returns; a test's
/// layer may.
pub fn exit(code: u8) {
    match PROCESS.active() {
        Some(layer) => layer.exit(code),
        None => SystemProcess.exit(code),
    }
}
/// Sealed token gating native OS dispatch in standalone `std.sys` helpers: the process runners
/// (`spawn_io`, `spawn_stdin`, `run_bytes`, `batch_run`, `run_prepared_batch`, `spawn_stdin_raw`,
/// `spawn_stdout_raw`, `run_raw_inherit`) fail `IoKind.Denied` on `None`, and
/// `ignore_sigpipe_scoped` returns an inactive guard. Defaults to `None` (and `priv` prevents
/// external calls and implicit `..` forwarding); only `SystemProcess` returns `Some`.
pub fn native_spawn_token() -> Option<NativeSpawnToken> {
    match PROCESS.active() {
        Some(layer) => layer.native_spawn_token(),
        None => SystemProcess.native_spawn_token(),
    }
}

// std/sys/process.blood
/// Runs `cmd` once through the selected [[std.sys.Process.run_status]] layer. Only exit code zero
/// succeeds. Any other status fails `Nonzero` with the complete output; I/O failures pass through.
#[cfg(test)]
pub fn run(cmd: &Command) -> Result<Output, rt::OneOf2<IoError, Nonzero>> {
    let output = rt::sys::process::run_status(cmd).map_err(rt::OneOf2::A)?;
    if !rt::exit_zero(output.status) {
        return Err(rt::OneOf2::B(Nonzero {
            output: output.clone(),
        }));
    }
    Ok(output)
}

// std/sys/process.blood
/// A deterministic `Process` for tests: an empty `program` fails `NotFound`; every other command
/// returns exit code `0` with empty `stdout` and `stderr`, so `run` never fails `Nonzero`.
#[cfg(test)]
pub struct Test;
#[cfg(test)]
impl Test {
    pub fn provide() -> rt::service::Provided {
        let layer = std::sync::Arc::new(Self);
        PROCESS.provide(layer)
    }
}
#[cfg(test)]
impl Process for Test {
    fn run_status(&self, cmd: &Command) -> Result<Output, IoError> {
        if cmd.program.is_empty() {
            return Err(rt::sys::io(IoKind::NotFound, ""));
        }
        Ok(Output {
            status: Exit::Code(0),
            stdout: Str::new(),
            stderr: Str::new(),
            timed_out: false,
            elapsed_ms: 0,
        })
    }
    /// A test process has no program file.
    fn self_path(&self) -> Result<Str, IoError> {
        Err(rt::sys::io(IoKind::NotFound, ""))
    }
    /// A test process is always process `1`.
    fn pid(&self) -> u32 {
        1
    }
    /// No process exists in a test host, so asking after any pid answers what a real host says of
    /// a writer that exited: `ESRCH`, which the caller reads as "gone".
    fn kill(&self, pid: u64, sig: i32) -> Result<(), Errno> {
        let _ = pid;
        let _ = sig;
        Err(Errno { code: libc::ESRCH })
    }
    /// A test process writes to no pipe, so there is no `SIGPIPE` to ignore.
    fn ignore_sigpipe(&self) {}
    /// Returns, so a test that reaches an exit keeps running.
    fn exit(&self, code: u8) {
        let _ = code;
    }
}
